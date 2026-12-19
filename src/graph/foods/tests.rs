use super::*;
use crate::graph::Channel;
use serde_json::json;

fn things() -> HashMap<String, Value> {
    let mut things = HashMap::new();
    things.insert("ingredient/olive-oil".into(), json!({ "names": { "en": "Olive oil", "fr": "Huile d'olive" } }));
    things.insert("ingredient/egg".into(), json!({ "names": { "en": "Egg" } }));
    things.insert("preparation/roux".into(), json!({ "names": { "en": "Roux" } }));
    things.insert("technique/sear".into(), json!({ "names": { "en": "Sear" } }));
    things
}

fn id(text: &str) -> SavedId {
    SavedId::parse(text).unwrap()
}

#[test]
fn only_ingredients_are_foods_listed_by_their_slug_in_id_order() {
    let foods = Foods::from_things(&things(), Channel::Draft);
    let ids: Vec<&str> = foods.listed().iter().map(|choice| choice.id.as_str()).collect();
    assert_eq!(ids, vec!["egg", "olive-oil"]);
}

#[test]
fn a_food_has_its_names_in_every_language_the_graph_has() {
    let foods = Foods::from_things(&things(), Channel::Draft);
    let oil = foods.choice(&id("olive-oil")).unwrap();
    assert_eq!(oil.name.text("fr"), "Huile d'olive");
    assert_eq!(oil.name.text("de"), "Olive oil");
}

#[test]
fn the_ids_for_the_model_are_every_food_in_id_order() {
    assert_eq!(Foods::from_things(&things(), Channel::Draft).ids(), vec![id("egg"), id("olive-oil")]);
}

#[test]
fn a_thing_with_an_id_or_name_this_server_cannot_read_is_left_out_and_counted() {
    let mut things = things();
    things.insert("ingredient/Bad_Id".into(), json!({ "names": { "en": "Bad" } }));
    things.insert("ingredient/no-english".into(), json!({ "names": { "fr": "Sans" } }));
    let foods = Foods::from_things(&things, Channel::Draft);
    assert_eq!(foods.listed().len(), 2);
    assert_eq!(foods.left_out(), 2);
}

fn bought(tier: &str) -> Value {
    json!({ "names": { "en": "Mayonnaise" }, "bought": { "value": true, "tier": tier } })
}

fn with(extra: &[(&str, Value)]) -> HashMap<String, Value> {
    let mut things = things();
    things.extend(extra.iter().map(|(id, thing)| (id.to_string(), thing.clone())));
    things
}

fn listed(foods: &Foods) -> Vec<&str> {
    foods.listed().iter().map(|choice| choice.id.as_str()).collect()
}

#[test]
fn a_preparation_a_shop_sells_is_a_food_listed_by_its_slug() {
    let foods = Foods::from_things(&with(&[("preparation/mayonnaise", bought("drafted"))]), Channel::Draft);
    assert_eq!(listed(&foods), vec!["egg", "mayonnaise", "olive-oil"]);
    assert_eq!(foods.choice(&id("mayonnaise")).unwrap().name.text("en"), "Mayonnaise");
}

#[test]
fn a_bought_food_is_named_in_the_graph_as_a_preparation_and_every_other_food_as_an_ingredient() {
    let foods = Foods::from_things(&with(&[("preparation/mayonnaise", bought("drafted"))]), Channel::Draft);
    assert_eq!(foods.graph_id(&id("mayonnaise")), "preparation/mayonnaise");
    assert_eq!(foods.graph_id(&id("egg")), "ingredient/egg");
    let held = [id("egg"), id("mayonnaise")].into_iter().collect();
    let named: Vec<String> = foods.graph_ids(&held).into_iter().collect();
    assert_eq!(named, vec!["ingredient/egg", "preparation/mayonnaise"]);
}

#[test]
fn a_production_graph_lists_only_a_reviewed_mark() {
    let drafted = Foods::from_things(&with(&[("preparation/mayonnaise", bought("drafted"))]), Channel::Production);
    assert!(!drafted.knows(&id("mayonnaise")));
    let reviewed = Foods::from_things(&with(&[("preparation/mayonnaise", bought("reviewed"))]), Channel::Production);
    assert!(reviewed.knows(&id("mayonnaise")));
}

#[test]
fn a_mark_that_says_false_or_has_an_unknown_tier_lists_nothing() {
    let not_bought = json!({ "names": { "en": "Mayonnaise" }, "bought": { "value": false, "tier": "reviewed" } });
    let foods = Foods::from_things(&with(&[("preparation/mayonnaise", not_bought)]), Channel::Draft);
    assert!(!foods.knows(&id("mayonnaise")));
    let foods = Foods::from_things(&with(&[("preparation/mayonnaise", bought("guessed"))]), Channel::Draft);
    assert!(!foods.knows(&id("mayonnaise")));
}

#[test]
fn a_bought_preparation_that_shares_its_slug_with_an_ingredient_gives_way_and_is_counted() {
    let stock = json!({ "names": { "en": "Vegetable stock" }, "bought": { "value": true, "tier": "drafted" } });
    let things = with(&[
        ("ingredient/vegetable-stock", json!({ "names": { "en": "Vegetable stock" } })),
        ("preparation/vegetable-stock", stock),
    ]);
    let foods = Foods::from_things(&things, Channel::Draft);
    assert_eq!(foods.graph_id(&id("vegetable-stock")), "ingredient/vegetable-stock");
    assert_eq!(foods.left_out(), 1);
}

#[test]
fn an_empty_list_knows_nothing() {
    let foods = Foods::empty();
    assert!(!foods.knows(&id("egg")));
    assert!(foods.listed().is_empty());
}

fn thigh() -> Value {
    json!({ "names": { "en": "Chicken thigh", "fr": "Haut de cuisse" }, "plurals": { "en": "Chicken thighs" } })
}

#[test]
fn a_counted_food_is_named_in_the_plural_of_the_cooks_language() {
    let egg = json!({ "names": { "en": "Egg", "fr": "Œuf" }, "plurals": { "en": "Eggs", "fr": "Œufs" } });
    assert_eq!(plural_name(&egg, "fr").as_deref(), Some("Œufs"));
    assert_eq!(plural_name(&thigh(), "en").as_deref(), Some("Chicken thighs"));
}

#[test]
fn a_language_with_no_words_for_the_food_gets_the_english_plural() {
    assert_eq!(plural_name(&thigh(), "de").as_deref(), Some("Chicken thighs"));
}

#[test]
fn a_language_with_only_the_singular_keeps_it_rather_than_mixing_in_english() {
    assert_eq!(plural_name(&thigh(), "fr"), None);
}

#[test]
fn an_uncountable_food_has_no_plural() {
    let rice = json!({ "names": { "en": "Rice" }, "plurals": { "en": "Rices" }, "uncountable": true });
    assert_eq!(plural_name(&rice, "en"), None);
    assert_eq!(plural_name(&json!({ "names": { "en": "Garlic" }, "plurals": {} }), "en"), None);
}
