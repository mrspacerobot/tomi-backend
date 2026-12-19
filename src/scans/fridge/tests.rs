use super::*;
use crate::graph::test_helpers::fixture_graph;

fn item(label: &str, ingredient: Option<&str>, confidence: f64) -> ModelItem {
    ModelItem { label: label.into(), ingredient: ingredient.map(Into::into), confidence, box_2d: None }
}

fn foods() -> Foods {
    fixture_graph().foods
}

#[test]
fn known_ingredients_are_kept_and_others_become_plain_labels() {
    let items = vec![
        item("eggs", Some("egg"), 0.9),
        item("jar of pesto", Some("pesto"), 0.7),
        item("leeks", Some("Leek!"), 0.5),
    ];
    let seen = checked(items, &foods());
    assert_eq!(seen[0].ingredient.as_ref().map(|id| id.as_str()), Some("egg"));
    assert_eq!(seen[1].ingredient, None);
    assert_eq!(seen[2].ingredient, None);
}

#[test]
fn confidence_is_kept_between_zero_and_one() {
    let items = vec![item("a", None, 7.0), item("b", None, -1.0), item("c", None, f64::NAN)];
    let confidences: Vec<f64> = checked(items, &foods()).iter().map(|seen| seen.confidence).collect();
    assert_eq!(confidences, vec![1.0, 0.0, 0.0]);
}

#[test]
fn blank_labels_are_dropped_and_long_answers_cut() {
    let mut items = vec![item("   ", Some("egg"), 1.0)];
    items.extend((0..100).map(|number| item(&"x".repeat(number + 200), None, 0.5)));
    let seen = checked(items, &foods());
    assert_eq!(seen.len(), MAX_ITEMS - 1);
    assert!(seen.iter().all(|item| item.label.chars().count() == 80));
}

fn boxed(raw: Vec<f64>) -> Option<PhotoArea> {
    let item = ModelItem { box_2d: Some(raw), ..item("eggs", Some("egg"), 0.9) };
    checked(vec![item], &foods())[0].area
}

#[test]
fn the_models_box_becomes_fractions_of_the_photo_from_its_top_left() {
    let area = boxed(vec![100.0, 250.0, 600.0, 750.0]);
    assert_eq!(area, Some(PhotoArea { x: 0.25, y: 0.1, width: 0.5, height: 0.5 }));
}

#[test]
fn a_box_past_the_edge_is_cut_at_the_photo() {
    let area = boxed(vec![-50.0, 900.0, 400.0, 1200.0]);
    assert_eq!(area, Some(PhotoArea { x: 0.9, y: 0.0, width: 0.1, height: 0.4 }));
}

#[test]
fn a_box_in_the_wrong_shape_is_dropped_and_the_item_kept() {
    let wrong =
        [vec![1.0, 2.0, 3.0], vec![0.0, 0.0, f64::NAN, 10.0], vec![500.0, 0.0, 400.0, 10.0], vec![0.0, 5.0, 10.0, 5.0]];
    for raw in wrong {
        assert_eq!(boxed(raw), None);
    }
    assert_eq!(checked(vec![item("eggs", Some("egg"), 0.9)], &foods()).len(), 1);
}

#[test]
fn an_item_without_a_box_is_sent_without_the_field() {
    let seen = checked(vec![item("eggs", Some("egg"), 0.9)], &foods());
    let json = serde_json::to_value(&seen[0]).unwrap();
    assert!(json.get("box").is_none());
}
