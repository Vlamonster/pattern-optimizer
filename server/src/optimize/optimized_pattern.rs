use serde::Serialize;

use crate::optimize::OptimizedItem;

/// The pattern sent back to the client.
#[derive(Serialize, Debug)]
pub struct OptimizedPattern {
    /// Optimized input items.
    #[serde(rename = "inputs")]
    pub inputs: Vec<OptimizedItem>,

    /// Optimized output items.
    #[serde(rename = "outputs")]
    pub outputs: Vec<OptimizedItem>,

    /// Expected duration in ticks.
    #[serde(rename = "duration")]
    pub duration: u64,

    /// How many times the base recipe the pattern holds.
    #[serde(rename = "multiplier")]
    pub multiplier: u64,

    /// Recipes per machine run.
    #[serde(rename = "parallel")]
    pub parallel: u64,
}
