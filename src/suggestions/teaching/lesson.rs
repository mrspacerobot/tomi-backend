//! The technique's lesson, read unchanged from its graph card: the method, the cues and the common mistakes.
//!
//! The lesson has no tier of its own: it is part of the technique card and is taught under the card's tier, which
//! teaching already requires. A lesson with a missing or blank part, or a sense outside the graph's closed list, is
//! left out; the introduction and the quiz are taught without it.

use super::source::nonblank;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize, Serialize)]
pub struct Lesson {
    how: Vec<String>,
    cues: Vec<Cue>,
    mistakes: Vec<Mistake>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Cue {
    sense: Sense,
    text: String,
}

/// The graph's closed list of senses (`schema/words.json`, `senses`).
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Sense {
    See,
    Hear,
    Smell,
    Feel,
    Taste,
}

#[derive(Debug, Deserialize, Serialize)]
struct Mistake {
    mistake: String,
    fix: String,
}

/// The lesson of a technique card, or none when any part of it is missing, empty or blank.
pub fn read(technique: &Value) -> Option<Lesson> {
    let lesson = Lesson::deserialize(technique).ok()?;
    lesson.complete().then_some(lesson)
}

impl Lesson {
    fn complete(&self) -> bool {
        let cues = self.cues.iter().map(|cue| cue.text.as_str());
        let mistakes = self.mistakes.iter().flat_map(|mistake| [mistake.mistake.as_str(), mistake.fix.as_str()]);
        let texts: Vec<&str> = self.how.iter().map(String::as_str).chain(cues).chain(mistakes).collect();
        !self.how.is_empty() && !self.cues.is_empty() && !self.mistakes.is_empty() && nonblank(&texts)
    }
}
