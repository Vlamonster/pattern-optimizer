//! Helpers for the unit tests: the recipe fixture and request builders.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::model::RecipeDatabase;
use crate::request::OptimizationRequest;

pub fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

pub fn database() -> RecipeDatabase {
    RecipeDatabase::load(&fixture_dir().join("recipes-test.json")).expect("fixture recipes")
}

pub fn item(id: &str, damage: u64) -> Value {
    json!({ "label": id, "name": id, "damage": damage, "maxSize": 64 })
}

pub fn fluid(name: &str) -> Value {
    json!({ "label": format!("drop of {name}"), "name": "ae2fc:fluid_drop", "damage": 0, "maxSize": 64,
            "fluidDrop": { "label": name, "name": name } })
}

pub const METAITEM: &str = "gregtech:gt.metaitem.01";

/// A request; `extra` is merged into the top level, `machine` is the machine object.
pub fn request(machine: Value, inputs: Value, outputs: Value, extra: Value) -> OptimizationRequest {
    let mut request = json!({ "version": "test", "machine": machine, "ticks": 20, "inputs": inputs, "outputs": outputs });
    for (key, value) in extra.as_object().expect("extra fields") {
        request[key] = value.clone();
    }
    serde_json::from_value(request).expect("request")
}

pub fn extruder_request(extra: Value) -> OptimizationRequest {
    request(
        json!({ "id": "Industrial Extrusion Machine", "recipes": ["Extruder"], "voltage": 2048 }),
        json!([item(METAITEM, 11305), item(METAITEM, 32351)]),
        json!([item(METAITEM, 23305)]),
        extra,
    )
}
