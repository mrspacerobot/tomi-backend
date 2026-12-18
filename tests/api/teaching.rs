//! Teaching is additive: malformed content refuses the launch, never the checked recipe.

use crate::helpers::*;
use serde_json::{json, Value};
use sqlx::PgPool;

pub mod fixtures;
mod policy;
mod selection;

const TECHNIQUE: &str = "technique/scramble";
const RECIPE: &str = "recipe/soft-scrambled-eggs";

async fn offer(pool: PgPool, graph: tomi_api::graph::Graph) -> Value {
    let app = server_with(pool, Setup { graph: Some(graph), ..Setup::default() });
    let foods = json!({"ingredients": ["egg", "butter", "cream", "salt"]});
    let reply = suggest(&app, &new_cook(), foods).await;
    assert_eq!(reply.body["recommended"]["recipeId"], RECIPE);
    reply.body["recommended"].clone()
}

#[sqlx::test(migrations = "./migrations")]
async fn quiz_questions_never_expose_answers(pool: PgPool) {
    let offer = offer(pool, fixture_graph()).await;
    let teaching = &offer["teaching"];
    assert_eq!(teaching["schemaVersion"], 1);
    let questions = teaching["quiz"].as_array().unwrap();
    assert!(!questions.is_empty());
    for question in questions {
        let fields = question.as_object().unwrap();
        assert_eq!(fields.len(), 4);
        for field in ["id", "question", "choices", "tier"] {
            assert!(fields.contains_key(field));
        }
    }
    assert_no_answers(&offer);
}

fn assert_no_answers(value: &Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                assert!(!["answerIndex", "explanation", "answer", "because"].contains(&key.as_str()));
                assert_no_answers(value);
            }
        }
        Value::Array(items) => items.iter().for_each(assert_no_answers),
        _ => {}
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unchanged_recipe_carries_pinned_graph_teaching(pool: PgPool) {
    let offer = offer(pool, fixture_graph()).await;
    let teaching = &offer["teaching"];
    assert_eq!(teaching["schemaVersion"], 1);
    assert_eq!(teaching["graphVersion"], "fixture");
    assert_eq!(teaching["graphChannel"], "draft");
    assert_eq!(teaching["language"], "en");
    assert_eq!(teaching["technique"]["id"], TECHNIQUE);
    assert_eq!(teaching["introduction"]["tier"], "drafted");
    assert_eq!(teaching, &fixtures::expected());
    let mut example = fixtures::expected_suggestion();
    example["teaching"]["graphVersion"] = json!("fixture");
    assert_eq!(offer, example);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_missing_introduction_keeps_browsing_and_refuses_teaching(pool: PgPool) {
    let graph = fixtures::changed(|body| body["things"][TECHNIQUE]["intro"] = Value::Null);
    let offer = offer(pool, graph).await;
    assert!(offer["recipe"]["steps"].is_array());
    assert_eq!(offer["teaching"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn blank_introduction_text_refuses_teaching(pool: PgPool) {
    for field in ["idea", "what", "why"] {
        let graph = fixtures::changed(|body| body["things"][TECHNIQUE]["intro"][field] = json!(" "));
        assert_eq!(offer(pool.clone(), graph).await["teaching"], Value::Null, "{field}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn missing_quiz_keeps_the_introduction(pool: PgPool) {
    let graph = fixtures::changed(|body| body["things"][TECHNIQUE]["quiz"] = Value::Null);
    let teaching = &offer(pool, graph).await["teaching"];
    assert!(teaching["introduction"].is_object());
    assert_eq!(teaching["quiz"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_invalid_answer_index_makes_the_quiz_unavailable(pool: PgPool) {
    let graph = fixtures::changed(|body| body["things"][TECHNIQUE]["quiz"][0]["answer"] = json!(999));
    let teaching = &offer(pool, graph).await["teaching"];
    assert!(teaching["introduction"].is_object());
    assert_eq!(teaching["quiz"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn repeated_question_ids_make_the_quiz_unavailable(pool: PgPool) {
    let graph = fixtures::changed(fixtures::duplicate_question);
    let teaching = &offer(pool, graph).await["teaching"];
    assert!(teaching["introduction"].is_object());
    assert_eq!(teaching["quiz"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn actual_recipe_techniques_are_selected_independent_of_order(pool: PgPool) {
    let graph = fixtures::changed(fixtures::multiple_techniques);
    assert_eq!(offer(pool, graph).await["teaching"]["technique"]["id"], TECHNIQUE);
}

#[sqlx::test(migrations = "./migrations")]
async fn malformed_quiz_fields_leave_a_valid_introduction(pool: PgPool) {
    for (field, value) in fixtures::invalid_quiz_fields() {
        let graph = fixtures::changed(|body| body["things"][TECHNIQUE]["quiz"][0][field] = value);
        let teaching = &offer(pool.clone(), graph).await["teaching"];
        assert!(teaching["introduction"].is_object(), "{field}");
        assert_eq!(teaching["quiz"], Value::Null, "{field}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn the_lesson_is_the_technique_cards_method_cues_and_mistakes_unchanged(pool: PgPool) {
    let lesson = &offer(pool, fixture_graph()).await["teaching"]["lesson"];
    let how = lesson["how"].as_array().unwrap();
    assert_eq!(how.len(), 5);
    assert_eq!(how[0], "Whisk the eggs with salt until no streaks of white are left.");
    let first_cue = json!({"sense": "see",
        "text": "Small, glossy curds held in a thick, creamy sauce, with no dry or browned bits."});
    assert_eq!(lesson["cues"][0], first_cue);
    assert_eq!(lesson["mistakes"][1]["mistake"], "Waiting until the eggs look done in the pan.");
    assert_eq!(lesson.as_object().unwrap().len(), 3);
}

/// One way a technique card's lesson can be malformed.
type Break = fn(&mut Value);

#[sqlx::test(migrations = "./migrations")]
async fn a_malformed_lesson_is_left_out_and_the_rest_of_the_teaching_stays(pool: PgPool) {
    let broken: [(&str, Break); 7] = [
        ("no method", |technique| technique["how"] = Value::Null),
        ("an empty method", |technique| technique["how"] = json!([])),
        ("a blank step", |technique| technique["how"][0] = json!(" ")),
        ("no cues", |technique| technique["cues"] = json!([])),
        ("an unknown sense", |technique| technique["cues"][0]["sense"] = json!("guess")),
        ("a blank fix", |technique| technique["mistakes"][0]["fix"] = json!("")),
        ("no mistakes", |technique| technique["mistakes"] = Value::Null),
    ];
    for (case, change) in broken {
        let graph = fixtures::changed(|body| change(&mut body["things"][TECHNIQUE]));
        let teaching = &offer(pool.clone(), graph).await["teaching"];
        assert!(teaching["introduction"].is_object(), "{case}");
        assert!(teaching["quiz"].is_array(), "{case}");
        assert_eq!(teaching["lesson"], Value::Null, "{case}");
    }
}
