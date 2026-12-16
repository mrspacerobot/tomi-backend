//! Which dishes the graph marks familiar, the simple dishes any home cook knows.
//!
//! A dish thing may carry `"familiar": {"value": true, "tier": "<tier>"}` (cooking-graph#33); absent means not
//! familiar. A graph that marks no dish at all predates the mark, which `Familiar::NoMarks` says in its type.

use super::tier::ContentTier;
use super::Channel;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

#[cfg(test)]
mod tests;

/// What the graph says about familiar dishes, decided once when it is loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Familiar {
    /// No dish says it is familiar: the graph predates the mark.
    NoMarks,
    /// The dishes marked familiar at a tier the graph's channel permits. Empty when every mark is below it.
    Dishes(BTreeSet<String>),
}

/// The statement as the graph writes it on a dish.
#[derive(Deserialize)]
struct Statement {
    value: bool,
    tier: ContentTier,
}

impl Familiar {
    /// Any dish that says it is familiar, whatever its tier, means the graph carries the mark. Then only the marks
    /// the channel permits count, so a production graph never falls back to every dish over an unreviewed mark.
    pub fn from_things(things: &HashMap<String, Value>, channel: Channel) -> Familiar {
        let dishes = things.iter().filter(|(id, _)| id.starts_with("dish/"));
        if !dishes.clone().any(|(_, dish)| says_familiar(dish)) {
            return Familiar::NoMarks;
        }
        let permitted = dishes.filter(|(_, dish)| permitted(dish, channel));
        Familiar::Dishes(permitted.map(|(id, _)| id.clone()).collect())
    }
}

fn says_familiar(dish: &Value) -> bool {
    dish.pointer("/familiar/value") == Some(&Value::Bool(true))
}

/// A mark with an unknown tier or another shape is not familiar: it fails closed, like teaching content.
fn permitted(dish: &Value, channel: Channel) -> bool {
    let Some(statement) = dish.get("familiar") else {
        return false;
    };
    let Ok(statement) = Statement::deserialize(statement) else {
        return false;
    };
    statement.value && statement.tier.permitted(channel)
}
