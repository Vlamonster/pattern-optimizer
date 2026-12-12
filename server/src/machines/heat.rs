//! Coil machines: blast furnaces, the alloy smelters, the dehydrator and the multi smelter.

use super::{Context, Feed};
use crate::error::Error;
use crate::gt::{self, HEAT_OVERCLOCK_THRESHOLD, Heat, Setup, coil_heat};

/// Heat from the recipe's special value; overclocks, discounts and refuses recipes that are too hot.
fn recipe_heat(machine: i64, recipe: i64) -> Heat {
    Heat {
        machine,
        recipe,
        overclock: true,
        discount: true,
        required: true,
    }
}

/// Electric and Mega Blast Furnace: coil heat + 100K per voltage tier above MV.
pub fn blast_furnace(context: &Context, max_parallel: u64) -> Setup {
    let heat = coil_heat(context.machine.coil_tier) + 100 * (context.tier as i64 - 2);
    context
        .setup(max_parallel, 1.0, 1.0)
        .heat(recipe_heat(heat, context.recipe.special as i64))
}

/// Volcanus: 8 parallels, 220%, 90% EU, coil heat without the voltage bonus.
pub fn volcanus(context: &Context) -> Setup {
    let heat = coil_heat(context.machine.coil_tier);
    context
        .setup(8, 2.2, 0.9)
        .heat(recipe_heat(heat, context.recipe.special as i64))
}

/// Utupu-Tanuri: 4 parallels, 220%, 50% EU, heat like a blast furnace.
pub fn utupu_tanuri(context: &Context) -> Setup {
    let heat = coil_heat(context.machine.coil_tier);
    context
        .setup(4, 2.2, 0.5)
        .heat(recipe_heat(heat, context.recipe.special as i64))
}

/// Mega Alloy Blast Smelter: 256 parallels, runs on the total EU/t of its hatches at 1A.
///
/// From the 4th coil tier on (TPV) every coil tier is 5% faster; before GTNH 2.9 the glass limits that bonus too
/// (at most glass tier - 2). Every coil tier above the recipe tier (Cupronickel counts as LV) takes 5% off the EU/t.
/// The glass must be at least the recipe's voltage tier; from GTNH 2.8.1 on UMV glass takes every recipe.
pub fn mega_alloy_blast_smelter(context: &Context) -> Result<Setup, Error> {
    const UMV: i64 = 12;
    let recipe_tier = context.recipe_tier();
    let glass = context.machine.glass_tier as i64;
    let any_recipe = context.pack.at_least(8, 1) && glass >= UMV;
    if glass < recipe_tier && !any_recipe {
        return Err(Error::TierTooLow {
            what: "Glass",
            provided: glass,
            required: recipe_tier,
        });
    }
    let coil = context.coil_level();
    let speed_bonus = if context.pack.at_least(9, 0) {
        coil - 3
    } else {
        (coil - 3).min(glass - 2)
    };
    let duration_modifier = if speed_bonus > 0 {
        1.0 - 0.05 * speed_bonus as f64
    } else {
        1.0
    };
    let discount_tiers = coil + 1 - recipe_tier;
    let eu = if discount_tiers < 0 {
        1.0
    } else {
        0.95f64.powi(discount_tiers as i32)
    };

    let mut setup = context
        .fed(Feed::Total, 256, 1.0, eu)
        .unlimited_tier_skips();
    setup.duration_modifier = duration_modifier;
    Ok(setup)
}

/// Zyngen: coil tier parallels per voltage tier, 5% faster per coil tier, a perfect overclock per 900K of coil heat.
pub fn zyngen(context: &Context) -> Setup {
    let coil = context.machine.coil_tier;
    let mut setup = context.setup(coil * context.tier, 1.0, 1.0).heat(Heat {
        machine: coil_heat(coil) * HEAT_OVERCLOCK_THRESHOLD / 900,
        recipe: 0,
        overclock: true,
        discount: false,
        required: false,
    });
    setup.duration_modifier = 100.0 / (100.0 + 5.0 * coil as f64);
    setup
}

/// Multi Smelter: 4 << coil tier parallels of furnace recipes at 4 EU/t and 128 ticks, regular overclocks on the
/// rounded-up hatch voltage at 1A.
pub fn multi_smelter(context: &Context) -> Setup {
    let parallel = 4u64 << context.machine.coil_tier.min(32);
    let voltage = gt::V[gt::tier(context.power.voltage_sum).clamp(0, 14) as usize];
    let mut setup = Setup::new(parallel, 1.0, 1.0, voltage, 1);
    setup.amperage_oc = false;
    setup.max_tier_skips = None;
    setup
}
