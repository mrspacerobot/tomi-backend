//! Where in the photo the model saw an item.
//!
//! The model answers in Gemini's box form: `[ymin, xmin, ymax, xmax]`, each
//! from 0 to 1000 across the photo. The app gets plain fractions of the
//! photo instead, measured from its top left corner.

use serde::{Deserialize, Serialize};

const SCALE: f64 = 1000.0;

/// A box around an item, as fractions of the photo's width and height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhotoArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PhotoArea {
    /// The box the model gave, or none when it is not four finite numbers
    /// that enclose some of the photo. A box past the edge is cut at it.
    pub fn from_model(raw: &[f64]) -> Option<PhotoArea> {
        let [ymin, xmin, ymax, xmax] = <[f64; 4]>::try_from(raw).ok()?;
        if !raw.iter().all(|value| value.is_finite()) {
            return None;
        }
        let (top, bottom) = (fraction(ymin), fraction(ymax));
        let (left, right) = (fraction(xmin), fraction(xmax));
        if bottom <= top || right <= left {
            return None;
        }
        Some(PhotoArea { x: left, y: top, width: rounded(right - left), height: rounded(bottom - top) })
    }
}

fn fraction(value: f64) -> f64 {
    rounded(value.clamp(0.0, SCALE) / SCALE)
}

/// Three decimals are a tenth of a percent of the photo, finer than any eye.
fn rounded(value: f64) -> f64 {
    (value * SCALE).round() / SCALE
}
