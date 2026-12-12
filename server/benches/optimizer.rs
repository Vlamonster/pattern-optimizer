//! `cargo bench`: the time to load a recipe version and to answer typical requests.

use std::hint::black_box;
use std::path::Path;

use criterion::{Criterion, criterion_group, criterion_main};
use recipe_optimizer::gt::Setup;
use recipe_optimizer::model::RecipeDatabase;
use recipe_optimizer::optimize;
use recipe_optimizer::request::OptimizationRequest;
use serde_json::json;

const RECIPES: &str = "recipes/recipes-2.9.2.json";

fn item(name: &str, damage: u64) -> serde_json::Value {
    json!({ "label": name, "name": name, "damage": damage, "maxSize": 64 })
}

fn requests() -> Vec<(&'static str, OptimizationRequest)> {
    let steel_ingot = item("gregtech:gt.metaitem.01", 11305);
    let request = |machine: serde_json::Value, inputs, outputs| {
        serde_json::from_value::<OptimizationRequest>(json!({
            "version": "2.9.2", "machine": machine, "ticks": 20, "inputs": inputs, "outputs": outputs,
        }))
        .expect("benchmark request")
    };
    vec![
        (
            "extruder",
            request(
                json!({ "id": "Industrial Extrusion Machine", "recipes": ["Extruder"], "voltage": 2048 }),
                json!([steel_ingot, item("gregtech:gt.metaitem.01", 32351)]),
                json!([item("gregtech:gt.metaitem.01", 23305)]),
            ),
        ),
        (
            "blast furnace",
            request(
                json!({ "id": "Blast Furnace", "recipes": ["Blast Furnace"], "voltage": 512, "coilTier": 1 }),
                json!([
                    item("gregtech:gt.metaitem.01", 2032),
                    item("gregtech:gt.metaitem.01", 2535),
                    json!({ "label": "drop of Oxygen", "name": "ae2fc:fluid_drop", "damage": 0, "maxSize": 64,
                            "fluidDrop": { "label": "Oxygen", "name": "oxygen" } }),
                ]),
                json!([steel_ingot]),
            ),
        ),
        (
            "multi smelter",
            request(
                json!({ "id": "Multi Smelter", "recipes": ["Multi Smelter"], "voltage": 512 }),
                json!([item("minecraft:cobblestone", 0)]),
                json!([item("minecraft:stone", 0)]),
            ),
        ),
        (
            "not found",
            request(
                json!({ "id": "Industrial Mixing Machine", "recipes": ["Multiblock Mixer"], "voltage": 2048 }),
                json!([item("minecraft:dirt", 0)]),
                json!([item("minecraft:diamond", 0)]),
            ),
        ),
    ]
}

fn benchmarks(c: &mut Criterion) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(RECIPES);
    assert!(
        path.exists(),
        "{} is missing: run ./fetch-recipes.sh 2.9.2 in server/",
        path.display()
    );
    let mut load = c.benchmark_group("load");
    load.sample_size(10);
    load.bench_function("recipes 2.9.2", |b| {
        b.iter(|| RecipeDatabase::load(&path).expect("recipes"))
    });
    load.finish();

    let database = RecipeDatabase::load(&path).expect("recipes");
    for (name, request) in requests() {
        c.bench_function(&format!("query/{name}"), |b| {
            b.iter(|| black_box(request.query(&database)).ok())
        });
        if let Ok((map, recipe)) = request.query(&database) {
            c.bench_function(&format!("optimize/{name}"), |b| {
                b.iter(|| {
                    let batch = optimize::batch(&request, &map, &recipe).expect("batch");
                    optimize::pattern(&request, &recipe, &batch).expect("pattern")
                })
            });
        }
    }

    let setup = Setup::new(64, 3.0, 0.9, 32_768, 16);
    c.bench_function("gt/run", |b| {
        b.iter(|| setup.run(black_box(480), black_box(200), u64::MAX))
    });
}

criterion_group!(optimizer, benchmarks);
criterion_main!(optimizer);
