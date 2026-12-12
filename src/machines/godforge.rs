//! Forge of the Gods modules. The formulas are those of the previous optimizer, not yet checked against GTNH 2.9.2.

use {
    super::Context,
    crate::{
        error::Error,
        gt::{Heat, Setup},
        request::{GorgeUpgrades, MachineConfiguration},
    },
};

struct Module {
    /// Base parallels.
    parallels: f64,
    /// Fuel to heat logarithm base without and with SEFCP.
    heat_base: (f64, f64),
    /// Exponent of the heat above 30,000K with NDPE.
    heat_exponent: f64,
}

const POWER_FORGE: Module = Module {
    parallels: 1024.0,
    heat_base: (1.5, 1.12),
    heat_exponent: 0.85,
};
const MELTING_CORE: Module = Module {
    parallels: 512.0,
    heat_base: (1.5, 1.18),
    heat_exponent: 0.80,
};

pub fn power_forge(context: &Context) -> Result<Setup, Error> {
    module(context, &POWER_FORGE)
}

pub fn melting_core(context: &Context) -> Result<Setup, Error> {
    module(context, &MELTING_CORE)
}

fn heat_cap(upgrades: &GorgeUpgrades) -> i64 {
    if upgrades.cnti {
        30_000
    } else {
        15_000
    }
}

fn effective_heat(machine: &MachineConfiguration, module: &Module) -> i64 {
    let upgrades = &machine.upgrades;
    let base = if upgrades.sefcp {
        module.heat_base.1
    } else {
        module.heat_base.0
    };
    let heat = ((machine.dtr.max(1) as f64).log2() / base.log2() * 1000.0) as i64 + 12_601;
    if upgrades.ndpe && heat > 30_000 {
        30_000 + ((heat - 30_000) as f64).powf(module.heat_exponent) as i64
    } else {
        heat.min(heat_cap(upgrades))
    }
}

fn module(context: &Context, module: &Module) -> Result<Setup, Error> {
    let machine = context.machine;
    let upgrades = &machine.upgrades;
    if !upgrades.start {
        return Err(Error::InvalidConfiguration(
            "the Forge of the Gods needs the START upgrade".into(),
        ));
    }

    let mut voltage: u64 = 2_000_000_000;
    if upgrades.giss {
        voltage += 100_000_000 * machine.dtr;
    }
    if upgrades.ngms {
        voltage = voltage.saturating_mul(4u64.saturating_pow(machine.rings as u32));
    }

    let mut parallels = module.parallels;
    if upgrades.sa {
        parallels *= 1.0 + machine.dtr as f64 / 15.0;
    }
    if upgrades.ctcdd {
        parallels *= 2.0;
    }

    let heat = effective_heat(machine, module);
    let recipe_heat = (context.recipe.special as i64).min(heat_cap(upgrades));
    let mut setup = Setup::new(
        parallels as u64,
        1.0,
        if upgrades.rec { 0.95 } else { 1.0 },
        voltage,
        1,
    )
    .unlimited_tier_skips()
    .heat(Heat {
        machine: heat,
        recipe: recipe_heat,
        overclock: true,
        discount: true,
        required: true,
    });
    if upgrades.igcc {
        setup.duration_modifier = 1.0 / (heat as f64).powf(0.01);
    }
    Ok(setup)
}
