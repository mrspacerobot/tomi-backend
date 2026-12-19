//! Graph content tiers preserve the graph vocabulary and obey its production review threshold.

use crate::graph::Channel;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContentTier {
    Drafted,
    Sourced,
    Reviewed,
    Verified,
    CookTested,
}

impl ContentTier {
    pub fn permitted(self, channel: Channel) -> bool {
        match channel {
            Channel::Draft => true,
            Channel::Production => matches!(self, Self::Reviewed | Self::Verified | Self::CookTested),
        }
    }
}

/// A mark the graph writes only to say yes, `{"value": true, "tier": "<tier>"}`: a dish's `familiar` or a
/// preparation's `bought`.
#[derive(Deserialize)]
struct Mark {
    value: bool,
    tier: ContentTier,
}

/// Whether the thing says yes to the mark at a tier the channel permits. A mark with an unknown tier or another shape
/// says no: it fails closed, like teaching content.
pub fn marked(thing: &Value, field: &str, channel: Channel) -> bool {
    let Some(mark) = thing.get(field) else {
        return false;
    };
    Mark::deserialize(mark).is_ok_and(|mark| mark.value && mark.tier.permitted(channel))
}
