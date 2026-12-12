use {
    crate::{
        error::Error,
        test_support::{METAITEM, database, extruder_request, fluid, item, request},
    },
    serde_json::json,
};

#[test]
fn finds_the_recipe_and_its_map() {
    let (map, recipe) = extruder_request(json!({})).query(&database()).unwrap();
    assert_eq!(map, "Extruder");
    assert_eq!((recipe.duration, recipe.energy_usage), (64, 120));
}

#[test]
fn searches_every_map_with_the_name() {
    // The fixture has two maps called "Extruder"; the copper rod recipe is in the second.
    let copper = request(
        json!({ "id": "Industrial Extrusion Machine", "recipes": ["Extruder"], "voltage": 2048 }),
        json!([item(METAITEM, 11035), item(METAITEM, 32351)]),
        json!([item(METAITEM, 23035)]),
        json!({}),
    );
    let (map, recipe) = copper.query(&database()).unwrap();
    assert_eq!((map.as_str(), recipe.duration), ("Extruder", 32));
}

#[test]
fn prefers_recipes_the_pattern_covers() {
    // Iron and coal dust also fit the 50x recipe; with oxygen in the pattern only the 1x recipe is covered.
    let furnace = json!({ "id": "Blast Furnace", "recipes": ["Blast Furnace"], "voltage": 512 });
    let with_oxygen = request(
        furnace.clone(),
        json!([item(METAITEM, 2032), item(METAITEM, 2535), fluid("oxygen")]),
        json!([item(METAITEM, 11305)]),
        json!({}),
    );
    assert_eq!(with_oxygen.query(&database()).unwrap().1.duration, 500);

    let without_oxygen = request(
        furnace,
        json!([item(METAITEM, 2032), item(METAITEM, 2535)]),
        json!([item(METAITEM, 11305)]),
        json!({}),
    );
    assert_eq!(without_oxygen.query(&database()).unwrap().1.duration, 3000);
}

#[test]
fn prefers_enabled_recipes() {
    let mixer = request(
        json!({ "id": "Industrial Mixing Machine", "recipes": ["Multiblock Mixer"], "voltage": 32 }),
        json!([item("minecraft:dirt", 0)]),
        json!([item("minecraft:diamond", 0)]),
        json!({}),
    );
    let (_, recipe) = mixer.query(&database()).unwrap();
    assert!(recipe.enabled);
    assert_eq!(recipe.duration, 20);
}

#[test]
fn matches_fluids_and_wildcards() {
    let electrolyzer = request(
        json!({ "id": "Industrial Electrolyzer", "recipes": ["Multiblock Electrolyzer"], "voltage": 32 }),
        json!([fluid("liquidnitrogen")]),
        json!([fluid("nitrogen")]),
        json!({}),
    );
    assert_eq!(
        electrolyzer.query(&database()).unwrap().0,
        "Multiblock Electrolyzer"
    );

    // Any plank meta matches the wildcard input.
    let assembler = request(
        json!({ "id": "Vacuum Freezer", "recipes": ["Assembler"], "voltage": 32 }),
        json!([item("minecraft:planks", 5)]),
        json!([item("minecraft:crafting_table", 0)]),
        json!({}),
    );
    assert!(assembler.query(&database()).is_ok());
}

#[test]
fn multi_smelter_uses_furnace_recipes() {
    let smelter = request(
        json!({ "id": "Multi Smelter", "recipes": ["Multi Smelter"], "voltage": 512 }),
        json!([item("minecraft:cobblestone", 0)]),
        json!([item("minecraft:stone", 0)]),
        json!({}),
    );
    let (map, recipe) = smelter.query(&database()).unwrap();
    assert_eq!(map, "Multi Smelter");
    assert_eq!((recipe.duration, recipe.energy_usage), (128, 4));
}

#[test]
fn query_errors() {
    let database = database();
    let unknown_map = request(
        json!({ "id": "Vacuum Freezer", "recipes": ["Nonexistent"], "voltage": 32 }),
        json!([item("minecraft:dirt", 0)]),
        json!([item("minecraft:diamond", 0)]),
        json!({}),
    );
    assert!(matches!(
        unknown_map.query(&database),
        Err(Error::MachineNotFound)
    ));

    let no_recipe = request(
        json!({ "id": "Vacuum Freezer", "recipes": ["Extruder"], "voltage": 32 }),
        json!([item("minecraft:dirt", 0)]),
        json!([item("minecraft:diamond", 0)]),
        json!({}),
    );
    assert!(matches!(
        no_recipe.query(&database),
        Err(Error::RecipeNotFound)
    ));

    let empty = request(
        json!({ "id": "Vacuum Freezer", "recipes": ["Extruder"], "voltage": 32 }),
        json!([]),
        json!([item(METAITEM, 23305)]),
        json!({}),
    );
    assert!(matches!(empty.query(&database), Err(Error::EmptyPattern)));
}

#[test]
fn validation_accepts_normal_requests() {
    extruder_request(json!({})).validate().unwrap();
    extruder_request(json!({ "multiplier": 64, "ticks": 1200 }))
        .validate()
        .unwrap();
}

#[test]
fn validation_rejects_impossible_values() {
    let invalid = |extra: serde_json::Value| {
        let result = extruder_request(extra.clone()).validate();
        assert!(
            matches!(result, Err(Error::InvalidRequest(_))),
            "{extra} was accepted"
        );
    };
    invalid(json!({ "ticks": 100_000_000 }));
    invalid(json!({ "multiplier": 0 }));
    invalid(json!({ "multiplier": 4_000_000_000u64 }));
    invalid(json!({ "inputs": vec![item(METAITEM, 1); 513] }));

    let machine = |field: &str, value: serde_json::Value| {
        let mut machine = json!({ "id": "Industrial Extrusion Machine", "recipes": ["Extruder"], "voltage": 2048 });
        machine[field] = value.clone();
        let result = extruder_request(json!({ "machine": machine })).validate();
        assert!(
            matches!(result, Err(Error::InvalidRequest(_))),
            "{field} = {value} was accepted"
        );
    };
    machine("width", json!(1_000_000_000_000u64));
    machine("coilTier", json!(16));
    machine("voltage", json!(1u64 << 50));
    machine("hatches", json!(1000));
    machine("speedModifier", json!(0.0));
    machine("speedModifier", json!(-1.0));
    machine("energyModifier", json!(1e9));
    machine("rings", json!(4));
    machine("recipes", json!(vec!["Extruder"; 65]));
    machine("recipes", json!(["x".repeat(257)]));
    machine("id", json!("x".repeat(257)));
    invalid(json!({ "version": "9".repeat(257) }));
    invalid(
        json!({ "inputs": [{"label": "x".repeat(300), "name": "a:b", "damage": 0, "maxSize": 64}] }),
    );
}

#[test]
fn malformed_requests_do_not_parse() {
    let parse = |value: serde_json::Value| {
        serde_json::from_value::<super::OptimizationRequest>(value).is_err()
    };
    assert!(parse(json!({ "version": "2.9.2" })), "missing machine");
    assert!(parse(
        json!({ "machine": {"id": "x", "recipes": []}, "ticks": -1, "inputs": [], "outputs": [] })
    ));
    assert!(parse(
        json!({ "machine": {"id": "x", "recipes": []}, "ticks": 1, "inputs": [{"name": 3}], "outputs": [] })
    ));
}
