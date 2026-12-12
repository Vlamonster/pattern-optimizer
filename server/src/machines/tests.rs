//! Each machine's parameters at one EV hatch (2048 V, voltage tier 4), checked against GT 5.09.54.277.

use serde_json::{Value, json};

use super::setup;
use crate::error::Error;
use crate::gt::{Pack, Setup};
use crate::model::GregTechRecipe;
use crate::request::MachineConfiguration;

fn machine(config: Value) -> MachineConfiguration {
    let mut config = config;
    let object = config.as_object_mut().expect("machine object");
    object.entry("recipes").or_insert(json!([]));
    object.entry("voltage").or_insert(json!(2048));
    serde_json::from_value(config).expect("machine configuration")
}

fn recipe(eut: u64, special: isize) -> GregTechRecipe {
    serde_json::from_value(json!({
        "en": true, "dur": 100, "eut": eut, "sp": special, "iI": [], "fI": [], "iO": [], "fO": []
    }))
    .expect("recipe")
}

fn setup_of(config: Value, map: &str) -> Result<Setup, Error> {
    setup(&machine(config), map, &recipe(30, 0))
}

#[track_caller]
fn check(config: Value, map: &str, parallel: u64, speed: f64, eu: f64) {
    let label = config.to_string();
    let setup = setup_of(config, map).unwrap_or_else(|error| panic!("{label}: {error}"));
    assert_eq!(setup.max_parallel, parallel, "{label}: parallels");
    assert!(
        (1.0 / setup.duration_modifier - speed).abs() < 1e-9,
        "{label}: speed {}",
        1.0 / setup.duration_modifier
    );
    assert!(
        (setup.eu_modifier - eu).abs() < 1e-9,
        "{label}: EU {}",
        setup.eu_modifier
    );
}

#[test]
fn processing_machines() {
    let cases: &[(Value, &str, u64, f64, f64)] = &[
        (
            json!({"id": "Industrial Bending Machine"}),
            "",
            24,
            6.0,
            1.0,
        ),
        (json!({"id": "Industrial Forming Press"}), "", 24, 6.0, 1.0),
        (
            json!({"id": "Industrial Extrusion Machine"}),
            "",
            24,
            3.5,
            1.0,
        ),
        (json!({"id": "Industrial Wire Factory"}), "", 16, 1.5, 0.75),
        (
            json!({"id": "Industrial Wire Factory", "itemPipeCasingTier": 3}),
            "",
            16,
            2.5,
            0.75,
        ),
        (
            json!({"id": "Industrial Sledgehammer", "solenoidTier": 2}),
            "",
            48,
            2.0,
            1.0,
        ),
        (
            json!({"id": "Dissection Apparatus", "itemPipeCasingTier": 2}),
            "",
            16,
            3.0,
            0.85,
        ),
        (json!({"id": "Fluid Shaper", "width": 2}), "", 32, 3.0, 0.8),
        (json!({"id": "Fluid Shaper", "width": 10}), "", 80, 3.0, 0.8),
        (
            json!({"id": "Industrial Cutting Factory", "tier": 1}),
            "",
            8,
            2.5,
            0.9,
        ),
        (
            json!({"id": "Industrial Cutting Factory", "tier": 4}),
            "",
            24,
            4.5,
            0.6,
        ),
        (
            json!({"id": "Large Fluid Extractor", "coilTier": 3}),
            "",
            8,
            1.7,
            0.8 * 0.81,
        ),
        (
            json!({"id": "Industrial Maceration Stack", "tier": 1}),
            "",
            8,
            1.6,
            1.0,
        ),
        (
            json!({"id": "Industrial Maceration Stack", "tier": 2}),
            "",
            32,
            6.4,
            1.0,
        ),
        (
            json!({"id": "Industrial Mixing Machine", "itemPipeCasingTier": 2}),
            "",
            32,
            4.0,
            1.0,
        ),
        (json!({"id": "Industrial Centrifuge"}), "", 32, 3.0, 0.9),
        (
            json!({"id": "Industrial Autoclave", "itemPipeCasingTier": 3, "pipeCasingTier": 3, "coilTier": 2}),
            "",
            36,
            1.5,
            0.75,
        ),
        (json!({"id": "Industrial Electrolyzer"}), "", 16, 2.8, 0.9),
        (json!({"id": "Ore Washing Plant"}), "", 16, 5.0, 1.0),
        (json!({"id": "Industrial Chemical Bath"}), "", 16, 5.0, 1.0),
        (
            json!({"id": "Industrial Precision Lathe", "itemPipeCasingTier": 2}),
            "",
            16,
            4.0,
            0.8,
        ),
        (json!({"id": "Large Sifter"}), "", 16, 5.0, 0.75),
        (
            json!({"id": "Large Thermal Refinery", "coilTier": 3, "solenoidTier": 2}),
            "",
            36,
            2.6,
            0.8 * 0.9025,
        ),
        (json!({"id": "Large Electric Compressor"}), "", 8, 2.0, 0.9),
        (
            json!({"id": "Magnetic Flux Exhibitor", "tier": 1}),
            "",
            8,
            1.1,
            0.8,
        ),
        (
            json!({"id": "Magnetic Flux Exhibitor", "tier": 5}),
            "",
            256,
            2.5,
            0.5,
        ),
        (json!({"id": "Big Barrel Brewery"}), "", 16, 1.5, 1.0),
        (json!({"id": "Cryogenic Freezer"}), "", 16, 3.0, 0.9),
        (json!({"id": "Vacuum Freezer"}), "", 1, 1.0, 1.0),
        (json!({"id": "Mega Vacuum Freezer"}), "", 256, 1.0, 1.0),
        (json!({"id": "Mega Chemical Reactor"}), "", 256, 1.0, 1.0),
        (json!({"id": "Large Chemical Reactor"}), "", 1, 1.0, 1.0),
        (
            json!({"id": "Mega Distillation Tower"}),
            "Distillation Tower",
            256,
            1.5,
            0.9,
        ),
        (
            json!({"id": "Mega Distillation Tower", "height": 4}),
            "Distillery",
            768,
            2.0,
            0.5,
        ),
        (
            json!({"id": "Electric Implosion Compressor", "tier": 3}),
            "",
            16,
            1.0,
            1.0,
        ),
        (json!({"id": "Circuit Assembly Line"}), "", 1, 1.0, 1.0),
    ];
    for (config, map, parallel, speed, eu) in cases {
        check(config.clone(), map, *parallel, *speed, *eu);
    }
}

#[test]
fn coke_oven_slices_and_casings() {
    check(
        json!({"id": "Industrial Coke Oven", "tier": 1, "width": 2, "coilTier": 1}),
        "",
        32,
        1.0,
        0.98,
    );
    check(
        json!({"id": "Industrial Coke Oven", "tier": 2, "width": 1, "coilTier": 2}),
        "",
        48,
        1.0,
        0.98 * 0.98,
    );
}

#[test]
fn heat_machines() {
    check(json!({"id": "Volcanus"}), "", 8, 2.2, 0.9);
    check(json!({"id": "Utupu-Tanuri"}), "", 4, 2.2, 0.5);
    check(
        json!({"id": "Multi Smelter", "coilTier": 2}),
        "",
        16,
        1.0,
        1.0,
    );
    check(json!({"id": "Mega Blast Furnace"}), "", 256, 1.0, 1.0);

    // Cupronickel (1801K) + 100K per tier above MV: 2001K at EV.
    let furnace = setup_of(json!({"id": "Blast Furnace", "coilTier": 1}), "").unwrap();
    assert_eq!(furnace.max_parallel, 1);
    assert_eq!(furnace.heat.as_ref().map(|heat| heat.machine), Some(2001));

    // Zyngen: coil tier parallels per voltage tier.
    let zyngen = setup_of(json!({"id": "Zyngen", "coilTier": 3}), "").unwrap();
    assert_eq!(zyngen.max_parallel, 12);
}

#[test]
fn blast_furnace_refuses_recipes_that_are_too_hot() {
    let furnace = machine(json!({"id": "Blast Furnace", "coilTier": 1}));
    let setup = setup(&furnace, "", &recipe(120, 3000)).unwrap();
    assert!(matches!(
        setup.run(120, 100, u64::MAX),
        Err(Error::NotEnoughHeat {
            provided: 2001,
            required: 3000
        })
    ));
}

#[test]
fn special_machines() {
    check(
        json!({"id": "Hyper-Intensity Laser Engraver", "laserAmperage": 1024}),
        "",
        10,
        3.5,
        0.8,
    );
    check(
        json!({"id": "Precise Auto-Assembler MT-3662", "tier": 2}),
        "Assembler",
        64,
        2.0,
        1.0,
    );
    check(
        json!({"id": "Precise Auto-Assembler MT-3662", "tier": 2}),
        "Precise Assembler",
        1,
        1.0,
        1.0,
    );

    let capped = setup_of(
        json!({"id": "Precise Auto-Assembler MT-3662", "machineCasingTier": 3}),
        "",
    )
    .unwrap();
    assert_eq!(capped.voltage, 512, "voltage capped at the HV casing");

    let laser = setup_of(
        json!({"id": "Hyper-Intensity Laser Engraver", "laserTier": 5}),
        "",
    )
    .unwrap();
    assert_eq!(
        laser.max_overclocks,
        Some(5),
        "laser tier IV + 1 - recipe tier LV"
    );
}

#[test]
fn legacy_machines() {
    check(
        json!({"id": "Industrial Material Press"}),
        "Bending Machine",
        16,
        6.0,
        1.0,
    );
    check(
        json!({"id": "Industrial Extrusion Machine", "legacy": true}),
        "",
        16,
        3.5,
        1.0,
    );
    check(
        json!({"id": "Industrial Electrolyzer", "legacy": true}),
        "",
        8,
        2.8,
        0.9,
    );
    check(
        json!({"id": "Industrial Centrifuge", "legacy": true}),
        "",
        24,
        2.25,
        0.9,
    );
    check(
        json!({"id": "Industrial Coke Oven", "legacy": true, "tier": 1}),
        "",
        18,
        1.0,
        0.84,
    );
    check(
        json!({"id": "High Current Industrial Arc Furnace", "width": 3}),
        "",
        12,
        3.5,
        1.0,
    );
    check(
        json!({"id": "Large Sifter Control Block"}),
        "",
        16,
        5.0,
        0.75,
    );
}

#[test]
fn power_configuration() {
    // Two 2A EV hatches: GregTech counts 4A and the voltage sum (4096 V, tier 5) for parallels.
    let two = setup_of(
        json!({"id": "Industrial Bending Machine", "hatches": 2}),
        "",
    )
    .unwrap();
    assert_eq!((two.voltage, two.amperage, two.max_parallel), (2048, 4, 30));

    let multi_amp = setup_of(
        json!({"id": "Industrial Bending Machine", "amperage": 16}),
        "",
    )
    .unwrap();
    assert_eq!((multi_amp.voltage, multi_amp.amperage), (2048, 16));

    // The old `energyUsage` alone: one hatch of that voltage.
    let old_style: MachineConfiguration = serde_json::from_value(
        json!({"id": "Industrial Bending Machine", "recipes": [], "energyUsage": 512}),
    )
    .unwrap();
    let setup = setup(&old_style, "", &recipe(30, 0)).unwrap();
    assert_eq!(
        (setup.voltage, setup.amperage, setup.max_parallel),
        (512, 1, 18)
    );
}

#[test]
fn overrides() {
    let config = json!({
        "id": "Industrial Bending Machine", "parallelsOffset": 3, "parallelsPerTier": 2,
        "speedModifier": 2.0, "energyModifier": 0.5, "maximumOverclockTier": 3
    });
    let setup = setup_of(config, "").unwrap();
    assert_eq!(setup.max_parallel, 11);
    assert_eq!(setup.duration_modifier, 0.5);
    assert_eq!(setup.eu_modifier, 0.5);
    assert_eq!(setup.max_overclocks, Some(2), "HV limit, LV recipe");
}

#[test]
fn configuration_errors() {
    let unknown = setup_of(json!({"id": "Fancy Machine"}), "");
    assert!(matches!(unknown, Err(Error::UnknownMachine(id)) if id == "Fancy Machine"));

    assert!(matches!(
        setup_of(json!({"id": "Industrial Arc Furnace"}), ""),
        Err(Error::UnsupportedMachine { .. })
    ));
    assert!(matches!(
        setup_of(
            json!({"id": "Industrial Bending Machine", "legacy": true}),
            ""
        ),
        Err(Error::InvalidConfiguration(_))
    ));
    assert!(matches!(
        setup_of(json!({"id": "Industrial Cutting Factory", "tier": 9}), ""),
        Err(Error::InvalidConfiguration(_))
    ));
    assert!(matches!(
        setup_of(json!({"id": "Magnetic Flux Exhibitor", "tier": 0}), ""),
        Err(Error::InvalidConfiguration(_))
    ));
    assert!(matches!(
        setup_of(json!({"id": "Helioflare Power Forge"}), ""),
        Err(Error::InvalidConfiguration(_))
    ));

    let unpowered: MachineConfiguration =
        serde_json::from_value(json!({"id": "Industrial Bending Machine", "recipes": []})).unwrap();
    assert!(matches!(
        setup(&unpowered, "", &recipe(30, 0)),
        Err(Error::InvalidConfiguration(_))
    ));

    let assembly_line = machine(json!({"id": "Component Assembly Line", "tier": 2}));
    assert!(matches!(
        setup(&assembly_line, "", &recipe(30, 5)),
        Err(Error::TierTooLow {
            what: "Casing",
            provided: 2,
            required: 5
        })
    ));

    let smelter = machine(json!({"id": "Mega Alloy Blast Smelter", "glassTier": 2}));
    assert!(matches!(
        setup(&smelter, "", &recipe(2048, 0)),
        Err(Error::TierTooLow {
            what: "Glass",
            provided: 2,
            required: 4
        })
    ));
}

const MACHINES: &[&str] = &[
    "Industrial Bending Machine",
    "Industrial Forming Press",
    "Industrial Extrusion Machine",
    "Industrial Wire Factory",
    "Industrial Sledgehammer",
    "Dissection Apparatus",
    "Fluid Shaper",
    "Industrial Cutting Factory",
    "Large Fluid Extractor",
    "Industrial Maceration Stack",
    "Industrial Mixing Machine",
    "Industrial Centrifuge",
    "Industrial Autoclave",
    "Industrial Electrolyzer",
    "Ore Washing Plant",
    "Industrial Chemical Bath",
    "Industrial Precision Lathe",
    "Large Sifter",
    "Large Thermal Refinery",
    "Large Electric Compressor",
    "Magnetic Flux Exhibitor",
    "Industrial Coke Oven",
    "Big Barrel Brewery",
    "Cryogenic Freezer",
    "Vacuum Freezer",
    "Mega Vacuum Freezer",
    "Mega Chemical Reactor",
    "Large Chemical Reactor",
    "Mega Distillation Tower",
    "Electric Implosion Compressor",
    "Blast Furnace",
    "Mega Blast Furnace",
    "Volcanus",
    "Mega Alloy Blast Smelter",
    "Utupu-Tanuri",
    "Zyngen",
    "Multi Smelter",
    "Hyper-Intensity Laser Engraver",
    "Precise Auto-Assembler MT-3662",
    "Circuit Assembly Line",
    "Component Assembly Line",
    "Pseudostable Black Hole Containment Field",
    "Neutron Activator",
    "Industrial Material Press",
    "High Current Industrial Arc Furnace",
    "Large Sifter Control Block",
    "Helioflare Power Forge",
    "Helioflux Melting Core",
];

/// Every machine over extreme but allowed configurations and recipes: results or errors, never a panic, and
/// sensible numbers. Runs with overflow checks in debug builds.
#[test]
fn no_configuration_panics() {
    let configurations = [
        json!({}),
        json!({"voltage": 8, "tier": 0, "coilTier": 0, "solenoidTier": 0, "itemPipeCasingTier": 0, "glassTier": 0}),
        json!({"voltage": 1u64 << 40, "hatches": 256, "amperage": 1u64 << 31, "tier": 15, "coilTier": 15,
               "solenoidTier": 15, "itemPipeCasingTier": 15, "pipeCasingTier": 15, "glassTier": 15,
               "width": 64, "height": 4096, "laserAmperage": 1u64 << 31, "laserTier": 15, "machineCasingTier": 15,
               "dtr": 1 << 20, "rings": 3,
               "upgrades": {"START": true, "GISS": true, "NGMS": true, "SA": true, "CTCDD": true, "SEFCP": true,
                            "NDPE": true, "REC": true, "IGCC": true}}),
        json!({"legacy": true, "tier": 2, "width": 3}),
        json!({"parallelsOffset": i32::MAX, "parallelsPerTier": 1 << 24, "speedModifier": 1e6, "energyModifier": 0.0,
               "maximumOverclockTier": 15}),
        json!({"speedModifier": 1e-6, "energyModifier": 1e6, "maximumOverclockTier": 0}),
    ];
    let recipes = [
        (1, 1, 0),
        (30, 0, 0),
        (120, 500, 1800),
        (u32::MAX as u64, i32::MAX as u64, 100_000),
        (8, 1, -5),
    ];
    for id in MACHINES {
        for configuration in &configurations {
            let mut config = configuration.clone();
            config["id"] = json!(id);
            let config = machine(config);
            config
                .validate()
                .unwrap_or_else(|error| panic!("{id} {configuration}: {error}"));
            for (eut, duration, special) in recipes {
                for map in ["", "Distillery", "Compressor", "Precise Assembler"] {
                    let mut recipe = recipe(eut, special as isize);
                    recipe.duration = duration;
                    let Ok(setup) = setup(&config, map, &recipe) else {
                        continue;
                    };
                    if let Ok(run) = setup.run(recipe.energy_usage, recipe.duration, u64::MAX) {
                        assert!(run.parallel >= 1, "{id} {configuration}: no parallels");
                    }
                    let _ = setup.run(recipe.energy_usage, recipe.duration, 1);
                }
            }
        }
    }
}

fn setup_in(pack: &str, config: Value, map: &str) -> Result<Setup, Error> {
    super::setup_for(Pack::parse(pack), &machine(config), map, &recipe(30, 0))
}

#[track_caller]
fn check_in(pack: &str, config: Value, parallel: u64, speed: f64, eu: f64) {
    let label = format!("{pack} {config}");
    let setup = setup_in(pack, config, "").unwrap_or_else(|error| panic!("{label}: {error}"));
    assert_eq!(setup.max_parallel, parallel, "{label}: parallels");
    assert!(
        (1.0 / setup.duration_modifier - speed).abs() < 1e-6,
        "{label}: speed {}",
        1.0 / setup.duration_modifier
    );
    assert!(
        (setup.eu_modifier - eu).abs() < 1e-6,
        "{label}: EU {}",
        setup.eu_modifier
    );
}

/// The GT++ machines of GTNH 2.7 and 2.8 at an EV hatch (tier 4), checked against GT 5.09.50.119 and 5.09.51.482.
#[test]
fn gt_plus_plus_machines_before_2_9() {
    for pack in ["2.7.4", "2.8.4"] {
        check_in(
            pack,
            json!({"id": "Industrial Material Press"}),
            16,
            6.0,
            1.0,
        );
        check_in(
            pack,
            json!({"id": "Industrial Extrusion Machine"}),
            16,
            3.5,
            1.0,
        );
        check_in(
            pack,
            json!({"id": "Industrial Wire Factory"}),
            16,
            3.0,
            0.75,
        );
        check_in(
            pack,
            json!({"id": "Industrial Cutting Factory"}),
            16,
            3.0,
            0.75,
        );
        check_in(
            pack,
            json!({"id": "Industrial Sledgehammer", "tier": 2}),
            64,
            2.0,
            1.0,
        );
        check_in(
            pack,
            json!({"id": "Industrial Maceration Stack", "tier": 1}),
            8,
            1.6,
            1.0,
        );
        check_in(
            pack,
            json!({"id": "Industrial Maceration Stack", "tier": 2}),
            32,
            1.6,
            1.0,
        );
        check_in(
            pack,
            json!({"id": "Industrial Mixing Machine"}),
            32,
            3.5,
            1.0,
        );
        check_in(pack, json!({"id": "Industrial Centrifuge"}), 24, 2.25, 0.9);
        check_in(pack, json!({"id": "Industrial Electrolyzer"}), 8, 2.8, 0.9);
        check_in(pack, json!({"id": "Ore Washing Plant"}), 16, 5.0, 1.0);
        check_in(pack, json!({"id": "Large Sifter"}), 16, 5.0, 0.75);
        check_in(pack, json!({"id": "Large Thermal Refinery"}), 32, 2.5, 0.8);
        check_in(pack, json!({"id": "Big Barrel Brewery"}), 16, 1.5, 1.0);
        check_in(
            pack,
            json!({"id": "Large Electric Compressor"}),
            8,
            2.0,
            0.9,
        );
        check_in(pack, json!({"id": "Volcanus"}), 8, 2.2, 0.9);
        check_in(pack, json!({"id": "Utupu-Tanuri"}), 4, 2.2, 0.5);
        check_in(
            pack,
            json!({"id": "Industrial Autoclave", "itemPipeCasingTier": 3, "pipeCasingTier": 3, "coilTier": 2}),
            36,
            1.5,
            0.75,
        );
        check_in(
            pack,
            json!({"id": "Magnetic Flux Exhibitor", "tier": 1}),
            8,
            1.1,
            0.8,
        );
        check_in(pack, json!({"id": "Mega Chemical Reactor"}), 256, 1.0, 1.0);
        check_in(
            pack,
            json!({"id": "Mega Distillation Tower"}),
            256,
            1.0,
            1.0,
        );
    }

    // Changed in 2.8.
    check_in("2.7.4", json!({"id": "Cryogenic Freezer"}), 4, 2.0, 1.0);
    check_in("2.8.4", json!({"id": "Cryogenic Freezer"}), 8, 2.2, 0.9);
    check_in(
        "2.7.4",
        json!({"id": "Industrial Coke Oven", "tier": 2}),
        24,
        1.0,
        0.84,
    );
    check_in(
        "2.8.4",
        json!({"id": "Industrial Coke Oven", "tier": 2}),
        30,
        1.0,
        0.84,
    );
    // 2.7 Lathe: Brass pipes (1 parallel, 0.8) + 2 per voltage tier, speed (0.8 + tier) / 4.
    check_in(
        "2.7.4",
        json!({"id": "Industrial Precision Lathe", "itemPipeCasingTier": 2}),
        9,
        1.2,
        0.8,
    );
    check_in(
        "2.8.4",
        json!({"id": "Industrial Precision Lathe", "itemPipeCasingTier": 2}),
        16,
        4.0,
        0.8,
    );
    // The arc furnace's 8 parallels per slice were only for plasma from 2.7.1 on.
    check_in(
        "2.7.0",
        json!({"id": "High Current Industrial Arc Furnace", "width": 1}),
        32,
        3.5,
        1.0,
    );
    check_in(
        "2.7.4",
        json!({"id": "High Current Industrial Arc Furnace", "width": 1}),
        4,
        3.5,
        1.0,
    );
}

#[test]
fn power_before_2_9() {
    // GT++ machines in 2.7: 1A of the summed hatch voltages rounded up to a tier (two EV hatches: IV).
    let press = setup_in(
        "2.7.4",
        json!({"id": "Industrial Material Press", "hatches": 2}),
        "",
    )
    .unwrap();
    assert_eq!((press.voltage, press.amperage), (8192, 1));
    // From 2.8: like every multiblock, two hatches at 2A each.
    let press = setup_in(
        "2.8.4",
        json!({"id": "Industrial Material Press", "hatches": 2}),
        "",
    )
    .unwrap();
    assert_eq!(
        (press.voltage, press.amperage, press.amperage_oc),
        (2048, 4, true)
    );

    // A single regular hatch on a GregTech multiblock: 2A without amperage overclocks in 2.7, 1A from 2.8.
    let freezer = setup_in("2.7.4", json!({"id": "Vacuum Freezer"}), "").unwrap();
    assert_eq!((freezer.amperage, freezer.amperage_oc), (2, false));
    let freezer = setup_in("2.8.4", json!({"id": "Vacuum Freezer"}), "").unwrap();
    assert_eq!((freezer.amperage, freezer.amperage_oc), (1, true));
}

#[test]
fn a_single_hatch_fits_twice_the_parallels_in_2_7() {
    // A machine on the standard power with one EV hatch and room for 16 parallels of a 512 EU/t recipe: its 2A
    // (4096 EU/t) fit 8 in 2.7, the 1A of later versions 4. (Mega machines run on the total EU/t in every version.)
    let run_in = |pack| {
        let mut setup = setup_in(pack, json!({"id": "Vacuum Freezer"}), "").unwrap();
        setup.max_parallel = 16;
        setup.run(512, 100, u64::MAX).unwrap()
    };
    assert_eq!(run_in("2.7.4").parallel, 8);
    assert_eq!(run_in("2.8.4").parallel, 4);
    assert_eq!(run_in("2.9.2").parallel, 4);
}

#[test]
fn special_machines_before_2_9() {
    // Laser engraver: 300% without an overclock limit until 2.7.2, then 350% up to the laser tier + 1.
    check_in(
        "2.7.2",
        json!({"id": "Hyper-Intensity Laser Engraver", "laserAmperage": 64}),
        64,
        3.0,
        0.8,
    );
    check_in(
        "2.7.4",
        json!({"id": "Hyper-Intensity Laser Engraver", "laserAmperage": 64}),
        64,
        3.5,
        0.8,
    );
    let early = setup_in(
        "2.7.2",
        json!({"id": "Hyper-Intensity Laser Engraver", "laserTier": 5}),
        "",
    )
    .unwrap();
    assert_eq!(early.max_overclocks, None);
    let late = setup_in(
        "2.8.4",
        json!({"id": "Hyper-Intensity Laser Engraver", "laserTier": 5}),
        "",
    )
    .unwrap();
    assert_eq!(late.max_overclocks, Some(5));

    // Multi Smelter: 2.7 with Kanthal coils (level 4) has 32 parallels at 512 ticks; 2.8 has 4 << 3.
    check_in(
        "2.7.4",
        json!({"id": "Multi Smelter", "coilTier": 3}),
        32,
        0.25,
        1.0 / 32.0,
    );
    check_in(
        "2.8.4",
        json!({"id": "Multi Smelter", "coilTier": 3}),
        32,
        1.0,
        1.0,
    );
}

#[test]
fn machines_added_in_2_9_are_refused_before_it() {
    for pack in ["2.7.4", "2.8.4"] {
        for id in [
            "Industrial Bending Machine",
            "Industrial Forming Press",
            "Industrial Chemical Bath",
        ] {
            let error = setup_in(pack, json!({"id": id}), "").unwrap_err();
            assert!(
                matches!(error, Error::UnsupportedMachine { .. }),
                "{pack} {id}: {error}"
            );
        }
    }
    assert!(setup_in("2.9.2", json!({"id": "Industrial Bending Machine"}), "").is_ok());
}
