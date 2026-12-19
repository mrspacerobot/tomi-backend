//! Graph recipes a cook may make tonight with their ingredients and restrictions.
//!
//! Code selects and ranks graph dishes using the cook's data.
//! The steps follow Tomi's plan: keep familiar dishes, filter by open skill level, cuisine,
//! kitchen, diet and avoid list, apply only graph-listed swaps, check
//! the final dish again, then rank.

use crate::graph::serving::CookFacts;
use crate::graph::{Familiar, Graph};
use crate::kernel::ids::SavedId;
use crate::library::{EquipmentList, Library, LocalizedText, Restrictions};
use crate::profile::Profile;
use crate::progress::OpenLevels;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

mod plan;
mod ranking;
mod routes;
mod suggestion;
mod teaching;
#[cfg(test)]
mod tests;

pub use routes::router;

pub use ranking::overlap_order;
pub use suggestion::{Suggestion, SuggestionContext};
pub use teaching::{answer_key, AnswerKey, KeyedQuestion};

/// A graph recipe that the cook may make tonight.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub recipe_id: String,
    pub source_recipe: Value,
    pub title: LocalizedText,
    pub skill: SavedId,
    pub level: u8,
    /// The graph's food things after its allowed swaps and omissions.
    pub ingredients: Vec<String>,
    /// Confirmed foods from tonight that this recipe uses.
    pub confirmed_ingredients: Vec<String>,
    pub swaps: Vec<AppliedSwap>,
    pub omitted: Vec<String>,
    pub missing: Vec<String>,
    pub equipment: Vec<String>,
    /// The recipe written for this cook: the steps, the amounts and what changed.
    pub recipe: crate::recipe::PreparedRecipe,
}

/// A graph-listed swap applied tonight, before the foods receive display names.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppliedSwap {
    pub removed: String,
    pub added: String,
    pub ratio: Option<crate::graph::serving::SwapRatio>,
    pub caveat: Option<String>,
}

/// What the cook brings tonight.
pub struct Tonight<'a> {
    pub profile: &'a Profile,
    /// Confirmed from the scan or typed, plus the cupboard staples.
    pub available: BTreeSet<SavedId>,
    /// Foods the cook confirmed tonight, excluding presumed cupboard staples.
    pub confirmed: BTreeSet<SavedId>,
    /// The skill levels the cook has reached; nothing locked is offered.
    pub open: &'a OpenLevels,
}

/// Every graph recipe this cook may be offered tonight.
pub fn candidates(library: &Library, graph: &Graph, tonight: &Tonight) -> Vec<Candidate> {
    let Ok(avoided) = library.restrictions.facts_to_avoid(&restrictions(tonight.profile)) else {
        return Vec::new();
    };
    let facts = CookFacts { avoided, at_hand: graph_ids(&tonight.available) };
    let kitchen = plan::Kitchen { graph, facts: &facts, tonight, equipment: &library.equipment };
    let recipes = graph.serving.recipes.iter();
    recipes.filter_map(|(recipe_id, recipe)| candidate((recipe_id, recipe), &kitchen)).collect()
}

/// The recipe for this cook, when their level, cuisines and kitchen allow it and it can be adapted for them.
fn candidate(recipe: (&str, &crate::graph::serving::ServedRecipe), kitchen: &plan::Kitchen) -> Option<Candidate> {
    let (recipe_id, recipe) = recipe;
    if !is_dish(&recipe.makes) || !on_first_menu(kitchen.graph, &recipe.makes) {
        return None;
    }
    let (skill, level) = eligible_level(kitchen.graph, recipe, kitchen.tonight)?;
    let source = kitchen.graph.thing(recipe_id)?;
    let profile = kitchen.tonight.profile;
    if !fits_cuisine(kitchen.graph, source, profile) || !has_tracked_equipment(kitchen.equipment, source, profile) {
        return None;
    }
    let title = serde_json::from_value::<LocalizedText>(source.get("names")?.clone()).ok()?;
    let source = plan::RecipeSource { id: recipe_id.to_string(), value: source.clone(), title, skill, level };
    plan::cook(&source, kitchen)
}

fn is_dish(makes: &str) -> bool {
    makes.starts_with("dish/")
}

/// The first menu holds only familiar dishes (the owner's decision of 16 December 2026); the rest wait for cuisine
/// sections. A graph that marks no dish yet offers every dish, so the menu is not emptied before the mark arrives.
fn on_first_menu(graph: &Graph, dish: &str) -> bool {
    match &graph.familiar {
        Familiar::NoMarks => true,
        Familiar::Dishes(familiar) => familiar.contains(dish),
    }
}

fn eligible_level(
    graph: &Graph,
    recipe: &crate::graph::serving::ServedRecipe,
    tonight: &Tonight,
) -> Option<(SavedId, u8)> {
    graph.program.levels_for(&recipe.techniques).into_iter().find_map(|(skill, level)| {
        let skill = SavedId::parse(&skill).ok()?;
        tonight.open.contains(&skill, level).then_some((skill, level))
    })
}

fn has_tracked_equipment(equipment: &EquipmentList, source: &Value, profile: &Profile) -> bool {
    let available = profile.equipment.as_ref().unwrap_or(&equipment.standard_kitchen);
    plan::equipment(source)
        .iter()
        .filter_map(|id| id.strip_prefix("equipment/"))
        .filter_map(|id| SavedId::parse(id).ok())
        .filter(|id| equipment.knows(id))
        .all(|id| available.contains(&id))
}

/// What the cook has, named as the graph names it.
fn graph_ids(available: &BTreeSet<SavedId>) -> BTreeSet<String> {
    available.iter().map(|id| format!("{}{id}", plan::INGREDIENT_PREFIX)).collect()
}

fn fits_cuisine(graph: &Graph, source: &Value, profile: &Profile) -> bool {
    let Some(makes) = source.get("makes").and_then(Value::as_str) else {
        return false;
    };
    let Some(cuisines) = graph.thing(makes).and_then(|dish| dish.get("belongs_to")).and_then(Value::as_array) else {
        return true;
    };
    !cuisines
        .iter()
        .filter_map(|link| link.get("thing").and_then(Value::as_str))
        .filter_map(|id| id.strip_prefix("cuisine/"))
        .filter_map(|id| SavedId::parse(id).ok())
        .any(|id| profile.cuisines_never.contains(&id))
}

/// The cook's restrictions as the ingredient table reads them.
pub fn restrictions(profile: &Profile) -> Restrictions<'_> {
    Restrictions { diet: profile.diet.as_ref(), avoid: &profile.avoid }
}
