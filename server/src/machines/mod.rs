//! How each multiblock processes a recipe, as GregTech parameters (see [`Setup`]).
//!
//! Numbers follow GT5-Unofficial 5.09.54.277 (GTNH 2.9.2), and [`older`] the machines of GTNH 2.7 and 2.8. Tiers in
//! the configuration use the numbering of machines.lua: voltage tiers ULV = 0, LV = 1, ...; coils Cupronickel = 1,
//! ...; item pipe casings Tin = 1, ...

mod godforge;
mod heat;
mod legacy;
mod older;
mod processing;
mod special;
#[cfg(test)]
mod tests;

use crate::error::Error;
use crate::gt::{self, Logic, Pack, Setup};
use crate::model::GregTechRecipe;
use crate::request::{MachineConfiguration, Power};

/// What a machine function gets to decide its [`Setup`].
pub struct Context<'a> {
    pub machine: &'a MachineConfiguration,
    /// The GTNH release the recipes are from.
    pub pack: Pack,
    pub power: Power,
    /// `GTUtility.getTier(getMaxInputVoltage())`, the tier most parallels scale with.
    pub tier: u64,
    /// The recipe map the recipe was found in, e.g. "Distillery".
    pub map: &'a str,
    pub recipe: &'a GregTechRecipe,
}

/// How a machine hands its energy hatches to the processing logic (`setProcessingLogicPower`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feed {
    /// `MTEMultiBlockBase`: the hatch voltage at the working amperage. From GTNH 2.8 on one regular hatch counts as
    /// 1A and more hatches as 2A each. In GTNH 2.7 a single hatch also gives its 2A, so twice the parallels fit its
    /// power, but without amperage overclocks: overclocks stop at the hatch's voltage tier.
    Hatches,
    /// The sum of the hatch voltages rounded up to a voltage tier, at 1A: GT++ machines in GTNH 2.7.
    RoundedUp,
    /// The total EU/t of all hatches at 1A (`getMaxInputEu`).
    Total,
}

impl Context<'_> {
    fn logic(&self) -> Logic {
        self.pack.logic()
    }

    /// A machine with the default processing logic at this machine's power.
    fn setup(&self, max_parallel: u64, speed: f64, eu: f64) -> Setup {
        self.fed(Feed::Hatches, max_parallel, speed, eu)
    }

    /// A machine with the default processing logic, given its hatches the `feed` way.
    fn fed(&self, feed: Feed, max_parallel: u64, speed: f64, eu: f64) -> Setup {
        let power = self.power;
        match feed {
            Feed::Hatches if self.logic() == Logic::Gt50 => {
                let single = power.hatches == 1 && !power.multi_amp;
                let amperage = if single { 2 } else { power.amperage };
                let mut setup = Setup::new(max_parallel, speed, eu, power.voltage, amperage);
                setup.amperage_oc = !single;
                setup
            }
            Feed::Hatches => Setup::new(max_parallel, speed, eu, power.voltage, power.amperage),
            Feed::RoundedUp => Setup::new(
                max_parallel,
                speed,
                eu,
                gt::round_up_voltage(power.voltage_sum),
                1,
            ),
            Feed::Total => Setup::new(max_parallel, speed, eu, power.total(), 1),
        }
    }

    /// Voltage tier of the recipe (`GTUtility.getTier(recipe.mEUt)`).
    fn recipe_tier(&self) -> i64 {
        gt::tier(self.recipe.energy_usage)
    }

    /// Coil tier as GregTech's `HeatingCoilLevel.getTier()`: Cupronickel = 0.
    fn coil_level(&self) -> i64 {
        self.machine.coil_tier as i64 - 1
    }
}

/// The GregTech parameters of `machine` for `recipe`, found in recipe map `map`, as in GTNH 2.9.
pub fn setup(
    machine: &MachineConfiguration,
    map: &str,
    recipe: &GregTechRecipe,
) -> Result<Setup, Error> {
    setup_for(Pack::LATEST, machine, map, recipe)
}

/// The GregTech parameters of `machine` for `recipe`, found in recipe map `map`, as in GTNH release `pack`.
pub fn setup_for(
    pack: Pack,
    machine: &MachineConfiguration,
    map: &str,
    recipe: &GregTechRecipe,
) -> Result<Setup, Error> {
    let mut setup = machine_setup(pack, machine, map, recipe)?;
    setup.logic = pack.logic();
    Ok(setup)
}

fn machine_setup(
    pack: Pack,
    machine: &MachineConfiguration,
    map: &str,
    recipe: &GregTechRecipe,
) -> Result<Setup, Error> {
    let power = match machine.id.as_str() {
        // Runs on neutron kinetic energy, not EU.
        "Neutron Activator" => machine.power().unwrap_or(Power {
            voltage: i32::MAX as u64,
            amperage: 1,
            voltage_sum: 8,
            hatches: 1,
            multi_amp: false,
        }),
        "Helioflare Power Forge" | "Helioflux Melting Core" => Power {
            voltage: 0,
            amperage: 1,
            voltage_sum: 0,
            hatches: 1,
            multi_amp: false,
        },
        _ => machine.power()?,
    };
    let context = Context {
        machine,
        pack,
        power,
        tier: gt::tier(power.voltage_sum).max(0) as u64,
        map,
        recipe,
    };

    if !pack.at_least(9, 0) {
        let setup = older::setup(&context)?;
        return Ok(apply_overrides(&context, setup));
    }

    if machine.legacy || legacy::always_legacy(&machine.id) {
        let setup = legacy::setup(&machine.id, &context).ok_or_else(|| {
            Error::InvalidConfiguration(format!("{} has no legacy version", machine.id))
        })?;
        return Ok(apply_overrides(&context, setup));
    }

    let setup = match machine.id.as_str() {
        "Industrial Bending Machine" | "Industrial Forming Press" => {
            processing::bending_and_forming(&context)
        }
        "Industrial Extrusion Machine" => processing::extruder(&context),
        "Industrial Wire Factory" => processing::wire_factory(&context),
        "Industrial Sledgehammer" => processing::sledgehammer(&context),
        "Dissection Apparatus" => processing::dissection_apparatus(&context),
        "Fluid Shaper" => processing::fluid_shaper(&context),
        "Industrial Cutting Factory" => processing::cutting_factory(&context)?,
        "Large Fluid Extractor" => processing::large_fluid_extractor(&context),
        "Industrial Maceration Stack" => processing::maceration_stack(&context),
        "Industrial Mixing Machine" => processing::mixer(&context),
        "Industrial Centrifuge" => processing::centrifuge(&context),
        "Industrial Autoclave" => processing::autoclave(&context),
        "Industrial Electrolyzer" => processing::electrolyzer(&context),
        "Ore Washing Plant" | "Industrial Chemical Bath" => processing::washer(&context),
        "Industrial Precision Lathe" => processing::lathe(&context),
        "Large Sifter" => processing::sifter(&context),
        "Large Thermal Refinery" => processing::thermal_refinery(&context),
        "Large Electric Compressor" => processing::compressor(&context),
        "Magnetic Flux Exhibitor" => processing::magnetic_flux_exhibitor(&context)?,
        "Industrial Coke Oven" => processing::coke_oven(&context),
        "Big Barrel Brewery" => processing::brewery(&context),
        "Cryogenic Freezer" => processing::cryogenic_freezer(&context),
        "Vacuum Freezer" => context.setup(1, 1.0, 1.0),
        "Mega Vacuum Freezer" => processing::mega_vacuum_freezer(&context),
        "Mega Chemical Reactor" => processing::mega_chemical_reactor(&context),
        "Large Chemical Reactor" => context.setup(1, 1.0, 1.0).perfect(),
        "Mega Distillation Tower" => processing::mega_distillation_tower(&context),
        "Electric Implosion Compressor" => processing::electric_implosion_compressor(&context),

        "Blast Furnace" | "Electric Blast Furnace" => heat::blast_furnace(&context, 1),
        "Mega Blast Furnace" => heat::blast_furnace(&context, 256),
        "Volcanus" => heat::volcanus(&context),
        "Mega Alloy Blast Smelter" => heat::mega_alloy_blast_smelter(&context)?,
        "Utupu-Tanuri" => heat::utupu_tanuri(&context),
        "Zyngen" => heat::zyngen(&context),
        "Multi Smelter" => heat::multi_smelter(&context),

        "Hyper-Intensity Laser Engraver" => special::laser_engraver(&context),
        "Precise Auto-Assembler MT-3662" => special::precise_auto_assembler(&context),
        "Circuit Assembly Line" => context.setup(1, 1.0, 1.0).perfect(),
        "Component Assembly Line" => special::component_assembly_line(&context)?,
        "Pseudostable Black Hole Containment Field" => special::black_hole_compressor(&context),
        "Neutron Activator" => special::neutron_activator(&context),
        "Industrial Arc Furnace" => {
            return Err(Error::UnsupportedMachine {
                machine: machine.id.clone(),
                reason: "its electrode logic is not modelled yet",
            });
        }

        "Helioflare Power Forge" => godforge::power_forge(&context)?,
        "Helioflux Melting Core" => godforge::melting_core(&context)?,

        other => return Err(Error::UnknownMachine(other.to_string())),
    };
    Ok(apply_overrides(&context, setup))
}

/// The optional overrides from machines.lua.
fn apply_overrides(context: &Context, mut setup: Setup) -> Setup {
    let machine = context.machine;
    if machine.parallels_offset.is_some() || machine.parallels_per_tier.is_some() {
        setup.max_parallel = machine.parallels_offset.unwrap_or(0)
            + machine.parallels_per_tier.unwrap_or(0) * context.tier;
    }
    if let Some(speed) = machine.speed_modifier {
        setup.duration_modifier = 1.0 / speed;
    }
    if let Some(eu) = machine.energy_modifier {
        setup.eu_modifier = eu;
    }
    if let Some(maximum_tier) = machine.maximum_overclock_tier {
        setup = setup.max_overclocks((maximum_tier as i64 - context.recipe_tier()).max(0) as u64);
    }
    setup
}
