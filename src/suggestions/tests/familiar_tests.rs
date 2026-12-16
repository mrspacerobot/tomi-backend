//! The first menu holds only familiar dishes, once the graph marks any.

use super::*;
use crate::graph::test_helpers::changed_fixture;
use serde_json::json;

const EGGS: &str = "recipe/soft-scrambled-eggs";

fn offered_from(graph: &Graph) -> Vec<String> {
    let library = library();
    let open = all_open(&library);
    let tonight =
        Tonight { profile: &Profile::default(), available: BTreeSet::new(), confirmed: BTreeSet::new(), open: &open };
    candidate_ids(&candidates(&library, graph, &tonight))
}

fn mark_familiar(body: &mut Value, dish: &str) {
    body["things"][dish]["familiar"] = json!({ "value": true, "tier": "drafted" });
}

#[test]
fn a_dish_the_graph_does_not_mark_familiar_is_not_offered_once_it_marks_any() {
    let graph = changed_fixture(|body| mark_familiar(body, "dish/soft-scrambled-eggs"));
    assert_eq!(offered_from(&graph), vec![EGGS]);
}

#[test]
fn every_marked_dish_is_offered() {
    let graph = changed_fixture(|body| {
        mark_familiar(body, "dish/soft-scrambled-eggs");
        mark_familiar(body, "dish/spinach-and-cheese-omelette");
    });
    assert_eq!(offered_from(&graph), vec![EGGS, OMELETTE]);
}

#[test]
fn a_graph_that_marks_no_dish_offers_every_dish() {
    assert_eq!(offered_from(&fixture_graph()), vec![PAN_SAUCE, EGGS, OMELETTE]);
}
