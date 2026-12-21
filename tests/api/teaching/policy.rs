//! Draft policy and adaptation compatibility are enforced before teaching reaches the app.

use super::*;

#[sqlx::test(migrations = "./migrations")]
async fn a_production_header_does_not_promote_draft_teaching(pool: PgPool) {
    let graph = fixtures::changed(|body| body["channel"] = json!("production"));
    assert_eq!(offer(pool, graph).await["teaching"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn reviewed_teaching_can_be_offered_on_production(pool: PgPool) {
    let graph = fixtures::changed(fixtures::reviewed);
    let teaching = &offer(pool, graph).await["teaching"];
    assert_eq!(teaching["graphChannel"], "production");
    assert_eq!(teaching["introduction"]["tier"], "reviewed");
    assert!(teaching["lesson"]["how"].is_array(), "the lesson is taught under the reviewed technique's tier");
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unknown_intro_tier_refuses_teaching(pool: PgPool) {
    let graph = fixtures::changed(|body| body["things"][TECHNIQUE]["intro"]["tier"] = json!("future"));
    assert_eq!(offer(pool, graph).await["teaching"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_production_quiz_below_reviewed_refuses_teaching(pool: PgPool) {
    let graph = fixtures::changed(|body| {
        fixtures::reviewed(body);
        body["things"][TECHNIQUE]["quiz"][0]["tier"] = json!("sourced");
    });
    assert_eq!(offer(pool, graph).await["teaching"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_production_technique_without_a_quiz_refuses_teaching(pool: PgPool) {
    for quiz in [Value::Null, json!([])] {
        let graph = fixtures::changed(|body| {
            fixtures::reviewed(body);
            body["things"][TECHNIQUE]["quiz"] = quiz.clone();
        });
        assert_eq!(offer(pool.clone(), graph).await["teaching"], Value::Null, "{quiz}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_production_technique_without_a_quiz_keeps_browsing(pool: PgPool) {
    let graph = fixtures::changed(|body| {
        fixtures::reviewed(body);
        body["things"][TECHNIQUE]["quiz"] = Value::Null;
    });
    assert!(offer(pool, graph).await["recipe"]["steps"].is_array());
}

#[sqlx::test(migrations = "./migrations")]
/// The lesson is written for the technique, so a stand-in swap keeps it (#80); the swap is still named.
async fn a_recipe_with_a_stand_in_swap_keeps_its_teaching(pool: PgPool) {
    let app = server(pool);
    let foods = json!({"ingredients": ["egg", "butter", "creme-fraiche", "salt"]});
    let reply = suggest(&app, &new_cook(), foods).await;
    let offer = &reply.body["recommended"];
    assert_eq!(offer["recipeId"], RECIPE);
    assert!(!offer["changes"]["swaps"].as_array().unwrap().is_empty());
    assert_eq!(offer["teaching"]["schemaVersion"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn each_production_teaching_dependency_must_be_reviewed(pool: PgPool) {
    for path in fixtures::tier_paths() {
        let graph = fixtures::changed(|body| fixtures::below_reviewed(body, &path));
        assert_eq!(offer(pool.clone(), graph).await["teaching"], Value::Null, "{path:?}");
    }
}
