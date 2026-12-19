//! Plans a graph recipe for tonight using the graph's safe choices, then adapts it for the cook.

use super::{AppliedSwap, Candidate, Tonight};
use crate::graph::serving::{CookFacts, PlannedSwap};
use crate::graph::Graph;
use crate::kernel::ids::SavedId;
use crate::library::{EquipmentList, LocalizedText};
use crate::recipe::{adapt, Basis, PreparedRecipe};
use serde_json::Value;
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

/// The facts the graph checks and the rest of tonight's data.
pub struct Kitchen<'a> {
    pub graph: &'a Graph,
    pub facts: &'a CookFacts,
    pub tonight: &'a Tonight<'a>,
    pub equipment: &'a EquipmentList,
}

pub struct RecipeSource {
    pub id: String,
    pub value: Value,
    pub title: LocalizedText,
    pub skill: SavedId,
    pub level: u8,
}

/// A graph recipe with its safe plan, adapted for the cook. `None` when a required line has no safe way, or when
/// the recipe cannot be adapted cleanly: a recipe that cannot be written for the cook is not offered.
pub fn cook(source: &RecipeSource, kitchen: &Kitchen) -> Option<Candidate> {
    let plan = kitchen.graph.serving.plan(&source.id, kitchen.facts).ok()??;
    let basis = Basis { graph: kitchen.graph, avoided: &kitchen.facts.avoided };
    match adapt(&source.id, &plan, &basis) {
        Ok(adapted) => Some(into_candidate(source, adapted, kitchen)),
        Err(error) => {
            log_not_adapted(&source.id, error.reason());
            None
        }
    }
}

/// Only the recipe and why: never a food, a restriction or the cook.
#[expect(clippy::cognitive_complexity, reason = "tracing's macro expands into branches no reader sees")]
fn log_not_adapted(recipe: &str, reason: &str) {
    tracing::warn!(recipe, reason, "a recipe could not be adapted and is not offered");
}

fn into_candidate(source: &RecipeSource, adapted: PreparedRecipe, kitchen: &Kitchen) -> Candidate {
    let (ingredients, confirmed_ingredients, missing) = foods_tonight(&adapted, kitchen);
    Candidate {
        recipe_id: source.id.clone(),
        source_recipe: source.value.clone(),
        title: source.title.clone(),
        skill: source.skill.clone(),
        level: source.level,
        missing,
        swaps: adapted.swaps.iter().map(applied).collect(),
        omitted: adapted.left_out.iter().map(|left_out| left_out.part.clone()).collect(),
        equipment: equipment(&source.value),
        ingredients,
        confirmed_ingredients,
        recipe: adapted,
    }
}

/// The recipe's foods, those of them the cook confirmed tonight, and those the cook does not have, all named as the
/// graph names them.
fn foods_tonight(adapted: &PreparedRecipe, kitchen: &Kitchen) -> (Vec<String>, Vec<String>, Vec<String>) {
    let ingredients = food_ids(adapted);
    let confirmed = held(&ingredients, &kitchen.graph.foods.graph_ids(&kitchen.tonight.confirmed));
    let missing = ingredients.iter().filter(|id| !kitchen.facts.at_hand.contains(*id)).cloned().collect();
    (ingredients, confirmed, missing)
}

/// The recipe's foods the cook holds, both named as the graph names them.
fn held(ingredients: &[String], holds: &BTreeSet<String>) -> Vec<String> {
    ingredients.iter().filter(|ingredient| holds.contains(*ingredient)).cloned().collect()
}

fn food_ids(adapted: &PreparedRecipe) -> Vec<String> {
    adapted.lines.iter().map(|line| line.food.clone()).collect()
}

fn applied(swap: &PlannedSwap) -> AppliedSwap {
    AppliedSwap {
        removed: swap.original.clone(),
        added: swap.instead.clone(),
        ratio: swap.ratio.clone(),
        caveat: swap.caveat.clone(),
    }
}

pub fn equipment(source: &Value) -> Vec<String> {
    source
        .get("equipment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}
