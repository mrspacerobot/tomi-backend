use super::*;
use serde_json::json;

const EGGS: &str = "dish/soft-scrambled-eggs";
const PILAF: &str = "dish/mujaddara";

fn things(entries: &[(&str, Value)]) -> HashMap<String, Value> {
    entries.iter().map(|(id, thing)| (id.to_string(), thing.clone())).collect()
}

fn marked(tier: &str) -> Value {
    json!({ "names": { "en": "A dish" }, "familiar": { "value": true, "tier": tier } })
}

fn unmarked() -> Value {
    json!({ "names": { "en": "A dish" } })
}

fn dishes(ids: &[&str]) -> Familiar {
    Familiar::Dishes(ids.iter().map(|id| id.to_string()).collect())
}

#[test]
fn a_graph_that_marks_no_dish_says_so() {
    let graph = things(&[(EGGS, unmarked()), (PILAF, unmarked())]);
    assert_eq!(Familiar::from_things(&graph, Channel::Draft), Familiar::NoMarks);
}

#[test]
fn only_the_marked_dishes_are_familiar() {
    let graph = things(&[(EGGS, marked("drafted")), (PILAF, unmarked())]);
    assert_eq!(Familiar::from_things(&graph, Channel::Draft), dishes(&[EGGS]));
}

#[test]
fn a_mark_that_says_false_is_not_familiar_and_marks_nothing() {
    let not_familiar = json!({ "familiar": { "value": false, "tier": "reviewed" } });
    let graph = things(&[(EGGS, marked("drafted")), (PILAF, not_familiar.clone())]);
    assert_eq!(Familiar::from_things(&graph, Channel::Draft), dishes(&[EGGS]));
    let only_false = things(&[(PILAF, not_familiar)]);
    assert_eq!(Familiar::from_things(&only_false, Channel::Draft), Familiar::NoMarks);
}

#[test]
fn production_counts_a_mark_only_from_reviewed_up() {
    let graph = things(&[(EGGS, marked("reviewed")), (PILAF, marked("sourced"))]);
    assert_eq!(Familiar::from_things(&graph, Channel::Production), dishes(&[EGGS]));
}

#[test]
fn a_production_graph_whose_marks_are_all_below_reviewed_offers_no_dish_rather_than_every_dish() {
    let graph = things(&[(EGGS, marked("drafted")), (PILAF, unmarked())]);
    assert_eq!(Familiar::from_things(&graph, Channel::Production), dishes(&[]));
}

#[test]
fn a_draft_graph_counts_every_known_tier() {
    let tiers = ["drafted", "sourced", "reviewed", "verified", "cook-tested"];
    for tier in tiers {
        let graph = things(&[(EGGS, marked(tier))]);
        assert_eq!(Familiar::from_things(&graph, Channel::Draft), dishes(&[EGGS]), "{tier}");
    }
}

#[test]
fn a_mark_with_an_unknown_tier_or_no_tier_is_not_familiar_but_switches_the_rule_on() {
    let no_tier = json!({ "familiar": { "value": true } });
    let graph = things(&[(EGGS, marked("future")), (PILAF, no_tier)]);
    assert_eq!(Familiar::from_things(&graph, Channel::Draft), dishes(&[]));
}

#[test]
fn only_dish_things_are_read() {
    let graph = things(&[("recipe/soft-scrambled-eggs", marked("drafted")), (PILAF, unmarked())]);
    assert_eq!(Familiar::from_things(&graph, Channel::Draft), Familiar::NoMarks);
}
