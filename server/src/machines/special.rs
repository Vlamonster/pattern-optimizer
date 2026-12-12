//! Machines with their own power or overclock rules.

use {
    super::Context,
    crate::{
        error::Error,
        gt::{self, Setup},
    },
};

/// Hyper-Intensity Laser Engraver: cube root of the laser source amperage in parallels, 350%, 80% EU. Overclocks stop
/// one tier above the laser source's tier.
pub fn laser_engraver(context: &Context) -> Setup {
    let parallel = (context.machine.laser_amperage as f64).cbrt().floor() as u64;
    let setup = context.setup(parallel, 3.5, 0.8);
    match context.machine.laser_tier {
        Some(laser_tier) => {
            setup.max_overclocks((laser_tier as i64 + 1 - context.recipe_tier()).max(0) as u64)
        }
        None => setup,
    }
}

/// Precise Auto-Assembler MT-3662: 2^(4 + casing tier) parallels (tier 0 = Imprecise, 1 = Mk-I, ...) at 200% in
/// assembler mode; 1 parallel at 100% in precise mode. The voltage is capped at the machine casing tier and recipes
/// cannot be above the machine's voltage tier.
pub fn precise_auto_assembler(context: &Context) -> Setup {
    let voltage = match context.machine.machine_casing_tier {
        Some(casing) => context.power.voltage.min(gt::V[casing.min(14) as usize]),
        None => context.power.voltage,
    };
    let mut setup = if context.map == "Precise Assembler" {
        Setup::new(1, 1.0, 1.0, voltage, context.power.amperage)
    } else {
        Setup::new(
            1 << (4 + context.machine.tier.min(4)),
            2.0,
            1.0,
            voltage,
            context.power.amperage,
        )
    };
    setup.max_tier_skips = Some(0);
    setup
}

/// Component Assembly Line: one recipe at a time, twice as fast per casing tier above the recipe's, on the total EU/t
/// of its hatches at 1A.
pub fn component_assembly_line(context: &Context) -> Result<Setup, Error> {
    let casing = context.machine.tier as i64;
    let required = context.recipe.special as i64;
    if casing < required {
        return Err(Error::TierTooLow {
            what: "Casing",
            provided: casing,
            required,
        });
    }
    let power = context.power;
    let mut setup = Setup::new(1, 1.0, 1.0, power.voltage.saturating_mul(power.amperage), 1)
        .unlimited_tier_skips();
    setup.duration_modifier = 0.5f64.powi((casing - required) as i32);
    Ok(setup)
}

/// Pseudostable Black Hole Containment Field, assumed to run below 20 stability: 32 parallels per tier of its total
/// EU/t for neutronium compressor recipes and no parallel limit for compressor recipes; 500%, 70% EU. Overclocks stop
/// at the hatch voltage tier.
pub fn black_hole_compressor(context: &Context) -> Setup {
    let power = context.power;
    let parallel = if context.map == "Compressor" {
        i32::MAX as u64
    } else {
        32 * gt::tier_extended(power.voltage.saturating_mul(power.amperage)).max(0) as u64
    };
    let overclocks = (gt::tier(power.voltage) - context.recipe_tier()).max(0) as u64;
    context.setup(parallel, 5.0, 0.7).max_overclocks(overclocks)
}

/// Neutron Activator: no overclocks; every Speeding Pipe Casing above 4 makes it 10% faster.
pub fn neutron_activator(context: &Context) -> Setup {
    let height = context.machine.height as i32;
    let duration = context.recipe.duration as f64 * 0.9f64.powi(height - 4);
    let mut setup = context.setup(1, 1.0, 1.0);
    setup.no_overclock = true;
    setup.max_tier_skips = None;
    setup.duration_modifier = 0.9f64.powi(height - 4);
    setup.duration_under_one_tick = Some(duration);
    setup
}
