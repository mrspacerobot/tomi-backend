//! A bought preparation the cook holds, such as a jar of mayonnaise, is at hand like any ingredient.

use super::*;
use crate::graph::test_helpers::changed_fixture;
use serde_json::{json, Value};

const EGGS: &str = "recipe/soft-scrambled-eggs";
const BOUGHT_BUTTER: &str = "preparation/clarified-butter";

/// Soft scrambled eggs made with bought clarified butter in place of butter.
fn eggs_with_bought_butter(body: &mut Value) {
    body["things"][BOUGHT_BUTTER]["bought"] = json!({ "value": true, "tier": "drafted" });
    let recipe = &mut body["things"][EGGS]["ingredients"][1];
    recipe["thing"] = json!(BOUGHT_BUTTER);
    let served = &mut body["serving"]["recipes"][EGGS];
    served["lines"][1]["thing"] = json!(BOUGHT_BUTTER);
    served["ingredients"][0] = json!(BOUGHT_BUTTER);
}

fn eggs_tonight(graph: &Graph, held: &[&str]) -> Candidate {
    let library = library();
    let open = all_open(&library);
    let profile = Profile::default();
    let tonight = Tonight { profile: &profile, available: ids(held), confirmed: ids(held), open: &open };
    let found = candidates(&library, graph, &tonight);
    found.into_iter().find(|candidate| candidate.recipe_id == EGGS).unwrap()
}

#[test]
fn a_bought_preparation_the_cook_holds_is_not_missing_and_counts_as_confirmed() {
    let graph = changed_fixture(eggs_with_bought_butter);
    let eggs = eggs_tonight(&graph, &["egg", "clarified-butter", "cream", "salt"]);
    assert_eq!(eggs.missing, Vec::<String>::new());
    assert!(eggs.confirmed_ingredients.contains(&BOUGHT_BUTTER.to_string()));
}

#[test]
fn a_bought_preparation_the_cook_does_not_hold_is_missing_by_its_graph_id() {
    let graph = changed_fixture(eggs_with_bought_butter);
    let eggs = eggs_tonight(&graph, &["egg", "cream", "salt"]);
    assert_eq!(eggs.missing, vec![BOUGHT_BUTTER.to_string()]);
}
