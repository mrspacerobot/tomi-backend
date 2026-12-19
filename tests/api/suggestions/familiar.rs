//! The first menu holds only dishes the graph marks familiar; a graph that marks none still offers every dish.

use super::{comfortable_cook, OMELETTE, PAN_SAUCE};
use crate::helpers::*;
use crate::teaching::fixtures::changed;
use axum::Router;
use serde_json::{json, Value};
use sqlx::PgPool;
use tomi_api::graph::Graph;

const EGGS: &str = "recipe/soft-scrambled-eggs";
/// Everything the pan sauce needs, which ranks it first while every dish is offered.
const PAN_SAUCE_AT_HOME: [&str; 6] = ["chicken-thigh", "garlic", "lemon", "white-wine", "butter", "spinach"];

fn mark(body: &mut Value, dish: &str, tier: &str) {
    body["things"][dish]["familiar"] = json!({"value": true, "tier": tier});
}

/// The eggs and the omelette are familiar; the pan sauce waits for its cuisine section.
fn eggs_familiar(body: &mut Value) {
    mark(body, "dish/soft-scrambled-eggs", "drafted");
    mark(body, "dish/spinach-and-cheese-omelette", "drafted");
}

fn open_server_with(pool: PgPool, graph: Graph) -> Router {
    server_with(pool, Setup { library: library_without_prerequisites(), graph: Some(graph), ..Setup::default() })
}

/// The recipes offered, the recommended one first.
async fn offered(app: &Router, ingredients: &[&str]) -> Vec<String> {
    let cook = comfortable_cook(app, json!({})).await;
    let reply = suggest(app, &cook, json!({"ingredients": ingredients})).await;
    assert_eq!(reply.status, axum::http::StatusCode::OK, "{}", reply.body);
    let recommended = reply.body["recommended"].as_object().map(|_| &reply.body["recommended"]);
    let alternatives = reply.body["alternatives"].as_array().into_iter().flatten();
    let all = recommended.into_iter().chain(alternatives);
    all.map(|offer| offer["recipeId"].as_str().unwrap().to_string()).collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn a_graph_that_marks_no_dish_offers_every_dish_as_before(pool: PgPool) {
    let app = open_server_with(pool, fixture_graph());
    let found = offered(&app, &PAN_SAUCE_AT_HOME).await;
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(found[0], PAN_SAUCE);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unmarked_dish_is_never_offered_once_the_graph_marks_any(pool: PgPool) {
    let app = open_server_with(pool, changed(eggs_familiar));
    for at_home in [&PAN_SAUCE_AT_HOME[..], &["chicken-thigh"]] {
        let found = offered(&app, at_home).await;
        assert!(!found.contains(&PAN_SAUCE.to_string()), "{found:?}");
        assert_eq!(found.len(), 2, "{found:?}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn marked_dishes_keep_the_usual_ranking(pool: PgPool) {
    let every_dish = open_server_with(pool.clone(), fixture_graph());
    let familiar_only = open_server_with(pool, changed(eggs_familiar));
    let omelette_at_home = ["egg", "spinach", "vegetarian-hard-cheese", "butter", "salt", "black-pepper"];
    for at_home in [&PAN_SAUCE_AT_HOME[..], &omelette_at_home, &["egg"]] {
        let mut usual = offered(&every_dish, at_home).await;
        usual.retain(|recipe| recipe != PAN_SAUCE);
        assert_eq!(offered(&familiar_only, at_home).await, usual, "{at_home:?}");
    }
    assert_eq!(offered(&familiar_only, &omelette_at_home).await, [OMELETTE, EGGS]);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_production_graph_offers_a_dish_only_when_its_mark_is_reviewed(pool: PgPool) {
    let graph = changed(|body| {
        body["channel"] = json!("production");
        mark(body, "dish/soft-scrambled-eggs", "reviewed");
        mark(body, "dish/spinach-and-cheese-omelette", "drafted");
    });
    let app = open_server_with(pool, graph);
    assert_eq!(offered(&app, &PAN_SAUCE_AT_HOME).await, [EGGS]);
}
