use super::*;

fn amount(value: f64, unit: Unit) -> RecipeAmount {
    RecipeAmount { value, unit }
}

#[test]
fn more_than_one_whole_piece_counts_several() {
    assert!(amount(4.0, Unit::Piece).counts_several());
    assert!(amount(1.5, Unit::Piece).counts_several());
}

#[test]
fn one_piece_or_part_of_one_does_not() {
    assert!(!amount(1.0, Unit::Piece).counts_several());
    assert!(!amount(0.5, Unit::Piece).counts_several());
}

#[test]
fn a_counting_unit_carries_the_plural_itself_so_the_food_does_not() {
    for unit in [Unit::Clove, Unit::Pinch, Unit::Sprig, Unit::Slice, Unit::Leaf, Unit::Gram, Unit::Tablespoon] {
        assert!(!amount(3.0, unit).counts_several(), "{unit:?}");
    }
}
