//! Teaching introductions and quizzes read unchanged from the pinned graph.

use super::Candidate;
use crate::graph::{Channel, Graph};
use crate::kernel::language::Language;
use serde::Serialize;

mod key;
mod lesson;
mod quiz;
mod selection;
mod source;
#[cfg(test)]
mod tests;

use crate::graph::tier::ContentTier;
pub use key::{answer_key, AnswerKey};
use lesson::Lesson;
pub use quiz::KeyedQuestion;
use quiz::Question;
use source::{Introduction, Technique, TechniqueSource};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Teaching {
    pub schema_version: u8,
    pub graph_version: String,
    pub graph_channel: &'static str,
    pub language: &'static str,
    pub technique: Technique,
    pub introduction: Introduction,
    /// The technique's method, cues and mistakes, taught before the cook; none when the card's lesson is incomplete.
    pub lesson: Option<Lesson>,
    pub quiz: Option<Vec<Question>>,
}

pub fn for_candidate(candidate: &Candidate, graph: &Graph, language: &Language) -> Option<Teaching> {
    if !compatible(candidate, graph) {
        return None;
    }
    let technique = selection::primary(candidate, graph)?;
    from_technique(&technique, graph, language)
}

/// A stand-in swap keeps the teaching, which is written for the technique, not the dish. A left-out part changes the
/// dish, so it still drops it.
fn compatible(candidate: &Candidate, graph: &Graph) -> bool {
    candidate.recipe.left_out.is_empty() && recipe_permitted(&candidate.recipe_id, &candidate.source_recipe, graph)
}

/// The recipe's own content tiers allow teaching it on this graph's channel.
fn recipe_permitted(recipe_id: &str, source_recipe: &serde_json::Value, graph: &Graph) -> bool {
    let Some(served) = graph.serving.recipes.get(recipe_id) else {
        return false;
    };
    let Ok(source_tier) = serde_json::from_value::<ContentTier>(source_recipe["tier"].clone()) else {
        return false;
    };
    let Ok(served_tier) = serde_json::from_value::<ContentTier>(serde_json::Value::String(served.tier.clone())) else {
        return false;
    };
    source_tier.permitted(graph.channel) && served_tier.permitted(graph.channel)
}

fn from_technique(id: &str, graph: &Graph, language: &Language) -> Option<Teaching> {
    let (source, quiz) = taught_parts(id, graph, language)?;
    let lesson = graph.thing(id).and_then(lesson::read);
    let quiz = quiz.map(|questions| questions.into_iter().map(KeyedQuestion::into_question).collect());
    Some(Teaching {
        schema_version: 1,
        graph_version: graph.version.clone(),
        graph_channel: graph.channel.as_str(),
        language: "en",
        technique: source.identity(id, language),
        introduction: source.intro,
        lesson,
        quiz,
    })
}

/// The technique's introduction and quiz, when today's teaching rules let it be taught at all.
fn taught_parts(id: &str, graph: &Graph, language: &Language) -> Option<(TechniqueSource, Option<Vec<KeyedQuestion>>)> {
    let thing = graph.thing(id)?;
    let source = permitted_source(thing, graph.channel, language)?;
    let quiz = quiz::read(thing, id, graph.channel);
    if !quiz_requirement_met(graph.channel, quiz.is_some()) {
        return None;
    }
    Some((source, quiz))
}

fn permitted_source(thing: &serde_json::Value, channel: Channel, language: &Language) -> Option<TechniqueSource> {
    let source: TechniqueSource = serde_json::from_value(thing.clone()).ok()?;
    source.permitted(channel, language).then_some(source)
}

/// Production teaches a technique only with its reviewed quiz, so a gap in the content is refused, not shown.
/// A draft graph may still lack one while the content is being written.
fn quiz_requirement_met(channel: Channel, has_quiz: bool) -> bool {
    match channel {
        Channel::Draft => true,
        Channel::Production => has_quiz,
    }
}
