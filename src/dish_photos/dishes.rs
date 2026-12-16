//! The pinned graph's dishes as photo work sees them: the recipe version a photo is tied to, and the foods it may
//! show.

use crate::graph::{sha256_hex, Graph};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

/// A dish recipe, the fingerprint a photo of it is tied to and every food its plate may show.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dish {
    pub recipe: String,
    pub title: String,
    pub recipe_fingerprint: String,
    pub shows: Vec<Food>,
}

/// A graph food and its English name, for the reviewer.
#[derive(Debug, Serialize)]
pub struct Food {
    pub id: String,
    pub name: String,
}

/// Every dish recipe the graph serves, in id order. Preparations such as a sauce get no photo.
pub fn dishes(graph: &Graph) -> Vec<Dish> {
    let served = graph.serving.recipes.iter().filter(|(_, recipe)| recipe.makes.starts_with("dish/"));
    served.filter_map(|(recipe, _)| dish(graph, recipe)).collect()
}

/// The recipe as the graph writes it, hashed: a photo of another version of it is stale.
pub fn fingerprint(source: &Value) -> String {
    sha256_hex(&source.to_string())
}

fn dish(graph: &Graph, recipe: &str) -> Option<Dish> {
    let source = graph.thing(recipe)?;
    let shows = foods(graph, source)?;
    Some(Dish { recipe: recipe.to_string(), title: english(source)?, recipe_fingerprint: fingerprint(source), shows })
}

/// Every food line of the recipe, optional parts included, so a photo never shows food a cook goes without.
fn foods(graph: &Graph, source: &Value) -> Option<Vec<Food>> {
    let lines = source.get("ingredients")?.as_array()?;
    let ids: BTreeSet<&str> = lines.iter().filter_map(|line| line.get("thing")?.as_str()).collect();
    ids.into_iter().map(|id| Some(Food { id: id.to_string(), name: english(graph.thing(id)?)? })).collect()
}

fn english(thing: &Value) -> Option<String> {
    thing.get("names")?.get("en")?.as_str().map(str::to_string)
}
