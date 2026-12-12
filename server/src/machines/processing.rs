//! Machines with the default processing logic: parallels, a speed bonus and an EU/t multiplier.

use {
    super::Context,
    crate::{
        error::Error,
        gt::{HEAT_OVERCLOCK_THRESHOLD, Heat, Setup},
    },
};

/// Industrial Bending Machine and Industrial Forming Press: 6 per tier, 600%.
pub fn bending_and_forming(context: &Context) -> Setup {
    context.setup(6 * context.tier, 6.0, 1.0)
}

/// Industrial Extrusion Machine: 6 per tier, 350%.
pub fn extruder(context: &Context) -> Setup {
    context.setup(6 * context.tier, 3.5, 1.0)
}

/// Industrial Wire Factory: 4 per tier, 100% + 50% per item pipe casing tier, 75% EU.
pub fn wire_factory(context: &Context) -> Setup {
    let speed = 1.0 + 0.5 * context.machine.item_pipe_casing_tier as f64;
    context.setup(4 * context.tier, speed, 0.75)
}

/// Industrial Sledgehammer: 6 per tier per solenoid tier, 200%.
pub fn sledgehammer(context: &Context) -> Setup {
    context.setup(6 * context.machine.solenoid_tier * context.tier, 2.0, 1.0)
}

/// Dissection Apparatus: 8 per item pipe casing tier, 300%, 85% EU.
pub fn dissection_apparatus(context: &Context) -> Setup {
    context.setup(8 * context.machine.item_pipe_casing_tier, 3.0, 0.85)
}

/// Fluid Shaper: (2 + 3 per width) per tier, 80% EU. It speeds up from 100% to 300% while running; patterns are
/// sized for the full 300%.
pub fn fluid_shaper(context: &Context) -> Setup {
    let width = context.machine.width.min(6);
    context.setup((2 + 3 * width) * context.tier, 3.0, 0.8)
}

/// Industrial Cutting Factory: depends on the sawblade in the controller (tier 1 = Tungsten Titanium Carbide,
/// 2 = Mysterious Crystal, 3 = Neutronium, 4 = Transcendent Metal).
pub fn cutting_factory(context: &Context) -> Result<Setup, Error> {
    let (parallel_per_tier, speed, eu) = match context.machine.tier {
        1 => (2, 2.5, 0.9),
        2 => (3, 3.0, 0.8),
        3 => (4, 3.5, 0.7),
        4 => (6, 4.5, 0.6),
        tier => {
            return Err(Error::InvalidConfiguration(format!(
                "sawblade tier must be 1 to 4, not {tier}"
            )));
        }
    };
    Ok(context.setup(parallel_per_tier * context.tier, speed, eu))
}

/// Large Fluid Extractor: 8 per solenoid tier, 150% + 10% per coil tier, 80% EU and 90% per coil tier.
pub fn large_fluid_extractor(context: &Context) -> Setup {
    let coil = context.coil_level().max(0);
    let speed = 1.5 + 0.1 * coil as f64;
    let eu = 0.8 * 0.9f64.powi(coil as i32);
    context.setup((8 * context.machine.solenoid_tier).max(1), speed, eu)
}

/// Industrial Maceration Stack: 2 per tier at 160%; with the upgrade chip (tier 2) 8 per tier at 640%.
pub fn maceration_stack(context: &Context) -> Setup {
    let tier = context.tier.max(1);
    if context.machine.tier >= 2 {
        context.setup(8 * tier, 6.4, 1.0)
    } else {
        context.setup(2 * tier, 1.6, 1.0)
    }
}

/// Industrial Mixing Machine: 8 per tier, 200% + 100% per item pipe casing tier.
pub fn mixer(context: &Context) -> Setup {
    let speed = 2.0 + context.machine.item_pipe_casing_tier as f64;
    context.setup(8 * context.tier, speed, 1.0)
}

/// Industrial Centrifuge: 4 to 8 per tier and 200% to 300% as its momentum builds up, 90% EU. Patterns are sized for
/// full momentum.
pub fn centrifuge(context: &Context) -> Setup {
    context.setup(8 * context.tier, 3.0, 0.9)
}

/// Industrial Autoclave: 12 per item pipe casing tier, 100% + 25% per coil tier, EU (12 - pipe casing tier) / 12.
pub fn autoclave(context: &Context) -> Setup {
    let machine = context.machine;
    let speed = 1.0 + 0.25 * machine.coil_tier as f64;
    let eu = (12.0 - machine.pipe_casing_tier as f64) / 12.0;
    context.setup(12 * machine.item_pipe_casing_tier, speed, eu)
}

/// Industrial Electrolyzer: 4 per tier, 280%, 90% EU.
pub fn electrolyzer(context: &Context) -> Setup {
    context.setup(4 * context.tier, 2.8, 0.9)
}

/// Ore Washing Plant and Industrial Chemical Bath: 4 per tier, 500%.
pub fn washer(context: &Context) -> Setup {
    context.setup(4 * context.tier, 5.0, 1.0)
}

/// Industrial Precision Lathe: 8 per item pipe casing tier, 400%, 80% EU.
pub fn lathe(context: &Context) -> Setup {
    context.setup(8 * context.machine.item_pipe_casing_tier, 4.0, 0.8)
}

/// Large Sifter: 4 per tier, 500%, 75% EU.
pub fn sifter(context: &Context) -> Setup {
    context.setup(4 * context.tier, 5.0, 0.75)
}

/// Large Thermal Refinery: 8 per tier + 2 per solenoid tier, 250% + 5% per coil tier, 80% EU and 95% per coil tier.
pub fn thermal_refinery(context: &Context) -> Setup {
    let coil = context.coil_level().max(0);
    let parallel = 8 * context.tier + 2 * context.machine.solenoid_tier;
    context.setup(
        parallel,
        2.5 + 0.05 * coil as f64,
        0.8 * 0.95f64.powi(coil as i32),
    )
}

/// Large Electric Compressor: 2 per tier, 200%, 90% EU.
pub fn compressor(context: &Context) -> Setup {
    context.setup(2 * context.tier, 2.0, 0.9)
}

/// Magnetic Flux Exhibitor: depends on the magnet (1 = Iron, 2 = Steel, 3 = Neodymium, 4 = Samarium, 5 = Tengam).
pub fn magnetic_flux_exhibitor(context: &Context) -> Result<Setup, Error> {
    let (parallel, eu, speed) = match context.machine.tier {
        1 => (8, 0.8, 1.1),
        2 => (24, 0.75, 1.25),
        3 => (48, 0.7, 1.5),
        4 => (96, 0.6, 2.0),
        5 => (256, 0.5, 2.5),
        tier => {
            return Err(Error::InvalidConfiguration(format!(
                "magnet tier must be 1 to 5, not {tier}"
            )));
        }
    };
    Ok(context.setup(parallel, speed, eu))
}

/// Industrial Coke Oven: 16 + 8 per extra slice (tier 1 casings) or 32 + 16 per slice (tier 2), 98% EU per coil tier.
pub fn coke_oven(context: &Context) -> Setup {
    let machine = context.machine;
    let parallel = if machine.tier >= 2 {
        32 + 16 * machine.width
    } else {
        16 + 8 * machine.width
    };
    context.setup(parallel, 1.0, 0.98f64.powi(machine.coil_tier as i32))
}

/// Big Barrel Brewery: 4 per tier, 150%.
pub fn brewery(context: &Context) -> Setup {
    context.setup(4 * context.tier, 1.5, 1.0)
}

/// Cryogenic Freezer: 16 parallels, 300%, 90% EU.
pub fn cryogenic_freezer(context: &Context) -> Setup {
    context.setup(16, 3.0, 0.9)
}

/// Mega Vacuum Freezer: 256 parallels; with subspace cooling (tier 1 = SpaceTime, 2 = Spatially Enlarged Fluid,
/// 3 = Eternity) that many overclocks are perfect.
pub fn mega_vacuum_freezer(context: &Context) -> Setup {
    let setup = context.setup(256, 1.0, 1.0);
    match context.machine.tier {
        0 => setup,
        tier => setup.heat(Heat {
            machine: tier as i64 * HEAT_OVERCLOCK_THRESHOLD,
            recipe: 0,
            overclock: true,
            discount: false,
            required: false,
        }),
    }
}

/// Mega Chemical Reactor: 256 parallels, perfect overclocks.
pub fn mega_chemical_reactor(context: &Context) -> Setup {
    context
        .setup(256, 1.0, 1.0)
        .perfect()
        .unlimited_tier_skips()
}

/// Mega Distillation Tower: 256 parallels at 150% and 90% EU; as a distillery 256 per two layers of height, 200% and
/// 50% EU.
pub fn mega_distillation_tower(context: &Context) -> Setup {
    let setup = if context.map == "Distillery" {
        context.setup(256 * (1 + context.machine.height / 2), 2.0, 0.5)
    } else {
        context.setup(256, 1.5, 0.9)
    };
    setup.unlimited_tier_skips()
}

/// Electric Implosion Compressor: 4^(piston tier - 1) parallels.
pub fn electric_implosion_compressor(context: &Context) -> Setup {
    let pistons = context.machine.tier.saturating_sub(1).min(15) as u32;
    context.setup(4u64.pow(pistons), 1.0, 1.0)
}
