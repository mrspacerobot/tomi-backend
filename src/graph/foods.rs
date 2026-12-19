//! The foods the graph knows, as the cook sees and types them: every ingredient, and every preparation a shop sells
//! ready-made, such as mayonnaise or puff pastry, with their names.
//!
//! A preparation is a food here only when it carries `"bought": {"value": true, "tier": "<tier>"}`
//! (cooking-graph#35) at a tier the graph's channel permits. A food is saved by its slug alone, so a bought
//! preparation whose slug an ingredient already has gives way to the ingredient; the graph refuses that pair.
//!
//! A food whose id or English name this server cannot read is left out and counted, never guessed at.

use crate::graph::steps::StepError;
use crate::graph::tier::marked;
use crate::graph::Channel;
use crate::kernel::ids::SavedId;
use crate::library::{Choice, LocalizedText};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

#[cfg(test)]
mod tests;

const INGREDIENT_PREFIX: &str = "ingredient/";
const PREPARATION_PREFIX: &str = "preparation/";

#[derive(Debug, Default)]
pub struct Foods {
    /// In id order, so a lookup can search it.
    listed: Vec<Choice>,
    /// The listed foods that are bought preparations; every other listed food is an ingredient.
    bought: BTreeSet<SavedId>,
    left_out: usize,
}

impl Foods {
    pub fn empty() -> Foods {
        Foods::default()
    }

    pub fn from_things(things: &HashMap<String, Value>, channel: Channel) -> Foods {
        let mut foods = Foods::default();
        for (slug, thing) in with_prefix(things, INGREDIENT_PREFIX) {
            foods.add(slug, thing);
        }
        let bought = with_prefix(things, PREPARATION_PREFIX).filter(|(_, thing)| marked(thing, "bought", channel));
        for (slug, thing) in bought {
            if things.contains_key(&format!("{INGREDIENT_PREFIX}{slug}")) {
                foods.left_out += 1;
            } else if let Some(id) = foods.add(slug, thing) {
                foods.bought.insert(id);
            }
        }
        foods.listed.sort_by(|left, right| left.id.cmp(&right.id));
        foods
    }

    fn add(&mut self, slug: &str, thing: &Value) -> Option<SavedId> {
        let Some(choice) = choice_of(slug, thing) else {
            self.left_out += 1;
            return None;
        };
        let id = choice.id.clone();
        self.listed.push(choice);
        Some(id)
    }

    pub fn listed(&self) -> &[Choice] {
        &self.listed
    }

    pub fn choice(&self, id: &SavedId) -> Option<&Choice> {
        let found = self.listed.binary_search_by(|choice| choice.id.cmp(id));
        found.ok().map(|at| &self.listed[at])
    }

    pub fn knows(&self, id: &SavedId) -> bool {
        self.choice(id).is_some()
    }

    pub fn left_out(&self) -> usize {
        self.left_out
    }

    /// The graph's id for a food the cook holds: a bought preparation's, or else an ingredient's.
    pub fn graph_id(&self, id: &SavedId) -> String {
        let prefix = if self.bought.contains(id) { PREPARATION_PREFIX } else { INGREDIENT_PREFIX };
        format!("{prefix}{id}")
    }

    /// The graph's ids for the foods a cook holds.
    pub fn graph_ids(&self, ids: &BTreeSet<SavedId>) -> BTreeSet<String> {
        ids.iter().map(|id| self.graph_id(id)).collect()
    }

    /// Every id, in id order, for the question put to the model.
    pub fn ids(&self) -> Vec<SavedId> {
        self.listed.iter().map(|choice| choice.id.clone()).collect()
    }
}

/// Every thing of one kind, by its slug.
fn with_prefix<'a>(things: &'a HashMap<String, Value>, prefix: &'a str) -> impl Iterator<Item = (&'a str, &'a Value)> {
    things.iter().filter_map(move |(id, thing)| Some((id.strip_prefix(prefix)?, thing)))
}

fn choice_of(slug: &str, thing: &Value) -> Option<Choice> {
    let id = SavedId::parse(slug).ok()?;
    let names = thing.get("names")?.clone();
    let name: LocalizedText = serde_json::from_value(names).ok()?;
    Some(Choice::named(&id, &name))
}

/// The English name of a food, or its English plural when asked for and the food has one.
/// An uncountable food has only its name, which is what a plural placeholder then prints.
pub fn english_name(id: &str, food: &Value, plural: bool) -> Result<String, StepError> {
    let Some(uncountable) = food.get("uncountable").and_then(Value::as_bool) else {
        return Err(StepError::UnknownFood(id.to_string()));
    };
    if plural && !uncountable {
        return word(food, "plurals").ok_or_else(|| StepError::MissingPlural(id.to_string()));
    }
    word(food, "names").ok_or_else(|| StepError::UnknownFood(id.to_string()))
}

/// The plural of a counted food in the cook's language, or the English plural when the graph has no words for the
/// food in that language. None for an uncountable food, and for a language that has only the singular, so a name
/// never mixes two languages.
pub fn plural_name(food: &Value, language: &str) -> Option<String> {
    if food.get("uncountable").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let in_language = |field: &str| food.get(field)?.get(language)?.as_str().map(str::to_string);
    if let Some(plural) = in_language("plurals") {
        return Some(plural);
    }
    if in_language("names").is_some() {
        return None;
    }
    word(food, "plurals")
}

fn word(food: &Value, field: &str) -> Option<String> {
    let found = food.get(field)?.get("en")?;
    found.as_str().map(str::to_string)
}
