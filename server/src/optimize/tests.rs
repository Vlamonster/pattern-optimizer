use {
    super::{Batch, WILDCARD, batch, pattern},
    crate::{
        error::Error,
        request::OptimizationRequest,
        test_support::{METAITEM, database, extruder_request, fluid, item, request},
    },
    serde_json::json,
};

fn optimize(request: &OptimizationRequest) -> Result<(Batch, super::OptimizedPattern), Error> {
    let (map, recipe) = request.query(&database())?;
    let batch = batch(request, &map, &recipe)?;
    let pattern = pattern(request, &recipe, &batch)?;
    Ok((batch, pattern))
}

fn electrolyzer(extra: serde_json::Value) -> OptimizationRequest {
    request(
        json!({ "id": "Industrial Electrolyzer", "recipes": ["Multiblock Electrolyzer"], "voltage": 2048, "hatches": 2 }),
        json!([fluid("liquidnitrogen")]),
        json!([fluid("nitrogen")]),
        extra,
    )
}

#[test]
fn one_ev_hatch_extruder() {
    // 24 parallels by tier, but 2048 EU/t feeds only 17 recipes of 120 EU/t, with no power left to overclock:
    // 64 ticks / 350% = 18 ticks.
    let (batch, pattern) = optimize(&extruder_request(json!({}))).unwrap();
    assert_eq!(
        batch,
        Batch {
            multiplier: 17,
            parallel: 17,
            ticks: 18
        }
    );
    assert_eq!(
        (pattern.multiplier, pattern.parallel, pattern.duration),
        (17, 17, 18)
    );

    let amounts: Vec<(u64, u64)> = pattern
        .inputs
        .iter()
        .map(|item| (item.meta, item.amount))
        .collect();
    assert_eq!(
        amounts,
        [(11305, 17), (32351, 1)],
        "the shape is not consumed and stays at 1"
    );
    assert_eq!(pattern.outputs[0].amount, 34);
}

#[test]
fn patterns_hold_whole_runs_near_the_requested_time() {
    let (batch, _) = optimize(&extruder_request(json!({ "ticks": 200 }))).unwrap();
    assert_eq!(batch.multiplier, batch.parallel * 11, "200 / 18 = 11 runs");
    assert_eq!(batch.ticks, 11 * 18);

    let (short, _) = optimize(&extruder_request(json!({ "ticks": 1 }))).unwrap();
    assert_eq!(short.multiplier, short.parallel, "at least one full run");
}

#[test]
fn multiplier_overrides_the_sizing() {
    let (batch, pattern) = optimize(&extruder_request(json!({ "multiplier": 5 }))).unwrap();
    assert_eq!(
        batch,
        Batch {
            multiplier: 5,
            parallel: 5,
            ticks: 18
        },
        "2400 EU/t after an overclock is too much"
    );

    // Four recipes overclocked take 4 x 120 x 4 = 1920 EU/t of 2048: 64 / 3.5 / 2 = 9 ticks.
    let (batch, _) = optimize(&extruder_request(json!({ "multiplier": 4 }))).unwrap();
    assert_eq!(
        batch,
        Batch {
            multiplier: 4,
            parallel: 4,
            ticks: 9
        }
    );

    let (batch, _) = optimize(&extruder_request(json!({ "multiplier": 40 }))).unwrap();
    assert_eq!(
        batch,
        Batch {
            multiplier: 40,
            parallel: 17,
            ticks: 3 * 18
        },
        "three runs"
    );
    assert_eq!(pattern.inputs[0].amount, 5);
    assert_eq!(pattern.outputs[0].amount, 10);
}

#[test]
fn input_bus_slots_cap_the_pattern() {
    let mut extruder = extruder_request(json!({ "ticks": 10_000 }));
    extruder.machine.input_slots = Some(2);
    let (batch, _) = optimize(&extruder).unwrap();
    assert_eq!(
        batch.multiplier, 128,
        "two stacks of steel; the shape takes no slot"
    );

    extruder.inputs[0].max_size = 16;
    let (batch, _) = optimize(&extruder).unwrap();
    assert_eq!(batch.multiplier, 32, "the pattern's stack size counts");
}

#[test]
fn fluid_hatch_capacity_caps_the_pattern() {
    let mut request = electrolyzer(json!({ "ticks": 10_000 }));
    request.machine.fluid_capacity = Some(16_000);
    let (batch, pattern) = optimize(&request).unwrap();
    assert_eq!(batch.multiplier, 16);
    assert_eq!(pattern.inputs[0].amount, 16_000);
    assert!(batch.ticks > 0);
}

#[test]
fn amounts_fit_in_a_java_int() {
    let (batch, pattern) = optimize(&electrolyzer(json!({ "multiplier": 2_000_000_000 }))).unwrap();
    assert!(batch.multiplier <= i32::MAX as u64 / 1000);
    for entry in pattern.inputs.iter().chain(&pattern.outputs) {
        assert!(
            entry.amount <= i32::MAX as u64,
            "{} x{}",
            entry.ln,
            entry.amount
        );
    }
}

#[test]
fn fluids_come_back_as_fluids_and_drops() {
    let (_, pattern) = optimize(&electrolyzer(json!({}))).unwrap();
    let input = &pattern.inputs[0];
    assert_eq!(input.fluid.as_deref(), Some("liquidnitrogen"));
    assert_eq!(
        input.id, "ae2fc:fluid_drop",
        "older clients still get a drop"
    );
    assert_eq!(input.nbt, "{Fluid: \"liquidnitrogen\"}");
}

#[test]
fn skip_and_restore() {
    let skipped = optimize(&extruder_request(json!({ "skip": true })))
        .unwrap()
        .1;
    assert_eq!(skipped.inputs.len(), 1, "the unconsumed shape is left out");

    let furnace = |extra| {
        request(
            json!({ "id": "Blast Furnace", "recipes": ["Blast Furnace"], "voltage": 512, "coilTier": 1 }),
            json!([item(METAITEM, 2032), item(METAITEM, 2535), fluid("oxygen")]),
            json!([item(METAITEM, 11305)]),
            extra,
        )
    };
    assert_eq!(
        optimize(&furnace(json!({}))).unwrap().1.outputs.len(),
        1,
        "only the pattern's outputs"
    );
    let restored = optimize(&furnace(json!({ "restore": true }))).unwrap().1;
    let outputs: Vec<&str> = restored
        .outputs
        .iter()
        .map(|output| output.ln.as_str())
        .collect();
    assert_eq!(outputs, ["Steel Ingot", "Carbon Dioxide"]);
}

#[test]
fn wildcards_and_missing_labels() {
    let assembler = request(
        json!({ "id": "Vacuum Freezer", "recipes": ["Assembler"], "voltage": 32 }),
        json!([item("minecraft:planks", 5)]),
        json!([item("minecraft:crafting_table", 0)]),
        json!({}),
    );
    let (_, pattern) = optimize(&assembler).unwrap();
    assert!(
        pattern.inputs.iter().all(|input| input.meta == WILDCARD),
        "any planks, also for the specific entry"
    );
    assert_eq!(pattern.inputs[1].ln, "minecraft:planks", "no label: the id");
}

#[test]
fn items_without_an_id_are_reported() {
    let database = database();
    let recipe = &database
        .machines
        .iter()
        .find(|machine| machine.name == "Assembler")
        .unwrap()
        .recipes[1];
    let request = extruder_request(json!({}));
    let batch = Batch {
        multiplier: 1,
        parallel: 1,
        ticks: 100,
    };
    let error = pattern(&request, recipe, &batch).unwrap_err();
    assert!(
        matches!(&error, Error::IncompleteRecipe(reason) if reason.contains("Mystery")),
        "{error}"
    );
}

#[test]
fn energy_errors_reach_the_caller() {
    let mut weak = extruder_request(json!({}));
    weak.machine.voltage = Some(32);
    assert!(matches!(
        optimize(&weak),
        Err(Error::VoltageTooLow { .. } | Error::NotEnoughEnergy { .. })
    ));
}
