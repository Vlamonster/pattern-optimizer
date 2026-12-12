use serde::Serialize;

/// One input or output of the optimized pattern.
#[derive(Serialize, Debug)]
pub struct OptimizedItem {
    /// Item registry name; `ae2fc:fluid_drop` for fluids, so older clients keep working.
    #[serde(rename = "id")]
    pub id: String,

    /// Display name.
    pub ln: String,

    #[serde(rename = "amount")]
    pub amount: u64,

    #[serde(rename = "meta")]
    pub meta: u64,

    /// NBT as JSON-like text; for fluid drops the fluid.
    #[serde(rename = "nbt")]
    pub nbt: String,

    /// For fluids: the fluid name, for clients that write fluids into patterns directly (GTNH 2.9).
    #[serde(rename = "fluid", skip_serializing_if = "Option::is_none")]
    pub fluid: Option<String>,
}
