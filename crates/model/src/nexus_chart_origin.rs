//! NexusOffice: the part a chart was read from. A [`crate::Chart`] holds what is drawn and edited
//! here; the rest of what a file says about the look of a chart (its lines, fonts, markers, axis
//! settings) stands in the part only, and is written back from there.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// The part a chart was read from, if it was. Where a chart came from is no part of what it is:
/// two charts that differ in this only are equal.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChartOrigin(pub Option<Arc<ChartPart>>);

impl PartialEq for ChartOrigin {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl ChartOrigin {
    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }
}

/// A chart part, as it was written, and the parts it points at.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartPart {
    pub xml: String,
    pub beside: Vec<BesideChart>,
}

/// A part a chart points at that points at nothing itself: its style, its colours.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BesideChart {
    /// The relationship's id in the chart part, and the last segment of its type.
    pub id: String,
    pub kind: String,
    pub xml: String,
}
