use super::*;
use crate::graph::test_helpers::{change_thing, fixture_graph};
use serde_json::json;

const EGGS: &str = "recipe/soft-scrambled-eggs";

fn eggs(graph: &Graph) -> Dish {
    dishes(graph).into_iter().find(|dish| dish.recipe == EGGS).unwrap()
}

#[test]
fn every_dish_recipe_is_listed_in_id_order() {
    let recipes: Vec<String> = dishes(&fixture_graph()).into_iter().map(|dish| dish.recipe).collect();
    let expected =
        ["recipe/seared-chicken-thighs-with-lemon-butter-pan-sauce", EGGS, "recipe/spinach-and-cheese-omelette"];
    assert_eq!(recipes, expected);
}

#[test]
fn a_recipe_that_makes_a_preparation_gets_no_photo() {
    let mut graph = fixture_graph();
    graph.serving.recipes.get_mut(EGGS).unwrap().makes = "preparation/scrambled-eggs".into();
    assert!(dishes(&graph).iter().all(|dish| dish.recipe != EGGS));
}

#[test]
fn a_photo_may_show_every_food_line_once_optional_parts_included() {
    let shown: Vec<(String, String)> =
        eggs(&fixture_graph()).shows.into_iter().map(|food| (food.id, food.name)).collect();
    let expected = [("butter", "Butter"), ("cream", "Cream"), ("egg", "Egg"), ("salt", "Salt")];
    let expected: Vec<(String, String)> =
        expected.iter().map(|(id, name)| (format!("ingredient/{id}"), name.to_string())).collect();
    assert_eq!(shown, expected);
}

#[test]
fn the_fingerprint_changes_with_the_recipe() {
    let before = eggs(&fixture_graph());
    let mut graph = fixture_graph();
    change_thing(&mut graph, EGGS, |recipe| recipe["yields"] = json!({"value": 3, "unit": "serving"}));
    assert_eq!(before.title, "Soft scrambled eggs");
    assert_eq!(before.recipe_fingerprint, fingerprint(fixture_graph().thing(EGGS).unwrap()));
    assert_ne!(eggs(&graph).recipe_fingerprint, before.recipe_fingerprint);
}
