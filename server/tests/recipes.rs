//! The shipped recipe files: each loads, and known 2.9.2 patterns keep their results.

use {
    recipe_optimizer::{model::RecipeDatabase, optimize, request::OptimizationRequest},
    serde_json::{Value, json},
    std::{path::Path, sync::OnceLock},
};

const METAITEM: &str = "gregtech:gt.metaitem.01";

fn recipes() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/recipes"))
}

fn gtnh_2_9_2() -> &'static RecipeDatabase {
    static DATABASE: OnceLock<RecipeDatabase> = OnceLock::new();
    DATABASE.get_or_init(|| {
        RecipeDatabase::load(&recipes().join("recipes-2.9.2.json")).expect("2.9.2 recipes")
    })
}

fn item(id: &str, damage: u64) -> Value {
    json!({ "label": id, "name": id, "damage": damage, "maxSize": 64 })
}

fn fluid(name: &str) -> Value {
    json!({ "label": name, "name": "ae2fc:fluid_drop", "damage": 0, "maxSize": 64,
            "fluidDrop": { "label": name, "name": name } })
}

/// (multiplier, parallels per run, ticks) for one pattern.
#[track_caller]
fn check(machine: Value, inputs: Value, outputs: Value, expected: (u64, u64, u64)) {
    let label = machine["id"].to_string();
    let request: OptimizationRequest = serde_json::from_value(json!({
        "version": "2.9.2", "machine": machine, "ticks": 20, "inputs": inputs, "outputs": outputs,
    }))
    .unwrap();
    request.validate().unwrap();
    let (map, recipe) = request
        .query(gtnh_2_9_2())
        .unwrap_or_else(|error| panic!("{label}: {error}"));
    let batch =
        optimize::batch(&request, &map, &recipe).unwrap_or_else(|error| panic!("{label}: {error}"));
    let pattern = optimize::pattern(&request, &recipe, &batch).unwrap();
    assert_eq!(
        (pattern.multiplier, pattern.parallel, pattern.duration),
        expected,
        "{label}"
    );
}

#[test]
fn every_recipe_file_loads() {
    let mut versions = 0;
    for entry in std::fs::read_dir(recipes()).unwrap() {
        let path = entry.unwrap().path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let database = RecipeDatabase::load(&path).unwrap_or_else(|error| panic!("{error}"));
            let recipes: usize = database
                .machines
                .iter()
                .map(|machine| machine.recipes.len())
                .sum();
            assert!(
                recipes > 100_000,
                "{}: only {recipes} recipes",
                path.display()
            );
            assert!(
                database.smelter.recipes.len() > 1000,
                "{}: smelting",
                path.display()
            );
            versions += 1;
        }
    }
    assert!(versions >= 4);
}

#[test]
fn gtnh_2_9_2_patterns() {
    let ev = |id: &str, maps: &[&str]| json!({ "id": id, "recipes": maps, "voltage": 2048 });
    let steel = item(METAITEM, 11305);

    check(
        ev("Industrial Extrusion Machine", &["Extruder"]),
        json!([steel, item(METAITEM, 32351)]),
        json!([item(METAITEM, 23305)]),
        (22, 22, 32),
    );
    let mut legacy = ev("Industrial Extrusion Machine", &["Extruder"]);
    legacy["legacy"] = json!(true);
    check(
        legacy,
        json!([steel, item(METAITEM, 32351)]),
        json!([item(METAITEM, 23305)]),
        (16, 16, 32),
    );

    check(
        ev("Industrial Bending Machine", &["Bending Machine"]),
        json!([steel]),
        json!([item(METAITEM, 17305)]),
        (48, 24, 18),
    );
    check(
        ev(
            "Industrial Material Press",
            &["Bending Machine", "Forming Press"],
        ),
        json!([steel]),
        json!([item(METAITEM, 17305)]),
        (80, 16, 20),
    );

    let mut electrolyzer = ev("Industrial Electrolyzer", &["Multiblock Electrolyzer"]);
    electrolyzer["hatches"] = json!(2);
    check(
        electrolyzer.clone(),
        json!([fluid("liquidnitrogen")]),
        json!([fluid("nitrogen")]),
        (40, 20, 20),
    );
    electrolyzer["fluidCapacity"] = json!(16_000);
    check(
        electrolyzer,
        json!([fluid("liquidnitrogen")]),
        json!([fluid("nitrogen")]),
        (16, 16, 5),
    );

    check(
        json!({ "id": "Multi Smelter", "recipes": ["Multi Smelter"], "voltage": 512 }),
        json!([item("minecraft:cobblestone", 0)]),
        json!([item("minecraft:stone", 0)]),
        (8, 8, 32),
    );
    check(
        json!({ "id": "Blast Furnace", "recipes": ["Blast Furnace"], "voltage": 512, "coilTier": 1 }),
        json!([item(METAITEM, 2032), item(METAITEM, 2535), fluid("oxygen")]),
        json!([steel]),
        (1, 1, 250),
    );
}

/// The `id` and `recipes` of every entry in client/machines.lua (comment lines skipped).
fn client_machines() -> Vec<(String, Vec<String>)> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../client/machines.lua");
    let text = std::fs::read_to_string(path).expect("client/machines.lua");
    let quoted = |line: &str| -> Vec<String> {
        line.split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect()
    };
    let mut machines = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("--"))
    {
        if line.starts_with("id = \"") {
            machines.push((quoted(line).remove(0), Vec::new()));
        } else if line.starts_with("recipes = {") {
            machines.last_mut().expect("recipes after an id").1 = quoted(line);
        }
    }
    machines
}

#[test]
fn every_client_machine_is_known_to_the_server() {
    let database = gtnh_2_9_2();
    let machines = client_machines();
    assert!(
        machines.len() > 30,
        "parsed only {} machines",
        machines.len()
    );
    for (id, maps) in machines {
        let config =
            serde_json::from_value(json!({ "id": id, "recipes": maps, "voltage": 2048 })).unwrap();
        let recipe = &database.machines[0].recipes[0];
        if let Err(recipe_optimizer::error::Error::UnknownMachine(id)) =
            recipe_optimizer::machines::setup(&config, "", recipe)
        {
            panic!("machines.lua: the server does not know '{id}'");
        }
        for map in &maps {
            let exists = map == "Multi Smelter"
                || database.machines.iter().any(|machine| &machine.name == map);
            assert!(
                exists,
                "machines.lua: {id} lists recipe map '{map}', which 2.9.2 does not have"
            );
        }
    }
}
