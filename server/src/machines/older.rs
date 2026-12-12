//! The machines of GTNH 2.7 (GT 5.09.50) and 2.8 (GT 5.09.51), before 2.9 replaced the GT++ ones with GregTech
//! machines. Names that 2.9 gave to a new machine are the GT++ machine here, whatever `legacy` says.

use super::{Context, Feed, heat, processing, special};
use crate::error::Error;
use crate::gt::{self, Setup};

/// Industrial Precision Lathe in GTNH 2.7, per item pipe casing (Tin = 1 to Black Plutonium = 8): base parallels and
/// speed.
const LATHE_PIPES: [(u64, f64); 8] = [
    (1, 0.75),
    (1, 0.8),
    (2, 0.9),
    (4, 1.0),
    (8, 1.5),
    (12, 2.0),
    (16, 3.0),
    (32, 4.0),
];

pub fn setup(context: &Context) -> Result<Setup, Error> {
    let pack = context.pack;
    let machine = context.machine;
    let tier = context.tier;
    let gt27 = !pack.at_least(8, 0);
    // GT++ machines run at 1A of their rounded-up voltage in 2.7, like any other multiblock from 2.8 on.
    let gtpp = if gt27 { Feed::RoundedUp } else { Feed::Hatches };
    // Machines that only overrode their power like GT++ when they have no multi-amp hatches.
    let unless_exotic = if gt27 && !context.power.multi_amp {
        Feed::RoundedUp
    } else {
        Feed::Hatches
    };

    Ok(match machine.id.as_str() {
        "Industrial Material Press" => context.fed(gtpp, 4 * tier, 6.0, 1.0),
        "Industrial Extrusion Machine" => context.fed(gtpp, 4 * tier, 3.5, 1.0),
        "Industrial Wire Factory" => context.fed(gtpp, 4 * tier, 3.0, 0.75),
        // `tier` is the anvil tier.
        "Industrial Sledgehammer" => context.fed(gtpp, 8 * machine.tier * tier, 2.0, 1.0),
        "Industrial Cutting Factory" => context.fed(gtpp, 4 * tier, 3.0, 0.75),
        "Industrial Maceration Stack" => {
            let per_tier = if machine.tier >= 2 { 8 } else { 2 };
            context.fed(gtpp, per_tier * tier.max(1), 1.6, 1.0)
        }
        "Industrial Mixing Machine" => context.fed(gtpp, 8 * tier, 3.5, 1.0),
        "Industrial Centrifuge" => context.fed(gtpp, 6 * tier, 2.25, 0.9),
        "Industrial Electrolyzer" => context.fed(gtpp, 2 * tier, 2.8, 0.9),
        "Ore Washing Plant" => context.fed(gtpp, 4 * tier, 5.0, 1.0),
        "Large Sifter" | "Large Sifter Control Block" => context.fed(gtpp, 4 * tier, 5.0, 0.75),
        "Large Thermal Refinery" => context.fed(gtpp, 8 * tier, 2.5, 0.8),
        "Cryogenic Freezer" if gt27 => context.fed(gtpp, 4, 2.0, 1.0),
        "Cryogenic Freezer" => context.fed(gtpp, 8, 2.2, 0.9),
        // `tier` is the casing tier: 1 = Heat Resistant, 2 = Heat Proof.
        "Industrial Coke Oven" => {
            let parallel = if gt27 {
                12 * machine.tier
            } else {
                6 + 12 * machine.tier
            };
            context.fed(gtpp, parallel, 1.0, (100.0 - 4.0 * tier as f64) / 100.0)
        }
        "High Current Industrial Arc Furnace" => {
            let plasma = if pack.at_least(7, 1) { 1 } else { 8 };
            context.fed(gtpp, plasma * machine.width * tier, 3.5, 1.0)
        }
        "Volcanus" => heat::volcanus(context).fed(context, gtpp),
        "Utupu-Tanuri" => heat::utupu_tanuri(context).fed(context, gtpp),
        "Zyngen" => heat::zyngen(context).fed(context, gtpp),
        "Mega Alloy Blast Smelter" => heat::mega_alloy_blast_smelter(context)?,
        "Multi Smelter" if gt27 => multi_smelter_27(context),
        "Multi Smelter" => heat::multi_smelter(context),
        "Blast Furnace" | "Electric Blast Furnace" => heat::blast_furnace(context, 1),
        "Mega Blast Furnace" => heat::blast_furnace(context, 256).fed(context, Feed::Total),

        "Big Barrel Brewery" => processing::brewery(context).fed(context, gtpp),
        "Dissection Apparatus" => processing::dissection_apparatus(context).fed(context, gtpp),
        // The Fluid Solidifier: 1A of the rounded-up voltage from GTNH 2.7.2 on, until 2.8.
        "Fluid Shaper" => {
            let feed = if gt27 && pack.at_least(7, 2) {
                Feed::RoundedUp
            } else {
                Feed::Hatches
            };
            processing::fluid_shaper(context).fed(context, feed)
        }
        "Industrial Autoclave" => processing::autoclave(context).fed(context, gtpp),
        "Industrial Precision Lathe" if gt27 => {
            let pipe = machine.item_pipe_casing_tier.clamp(1, 8) as usize - 1;
            let (parallel, speed) = LATHE_PIPES[pipe];
            context.fed(gtpp, parallel + 2 * tier, (speed + tier as f64) / 4.0, 0.8)
        }
        "Industrial Precision Lathe" => processing::lathe(context),
        "Large Electric Compressor" => processing::compressor(context).fed(context, gtpp),
        // The total EU/t at 1A until GTNH 2.7.2, then 1A of the rounded-up voltage.
        "Large Fluid Extractor" => {
            let feed = match () {
                _ if !gt27 => Feed::Hatches,
                _ if pack.at_least(7, 2) => Feed::RoundedUp,
                _ => Feed::Total,
            };
            processing::large_fluid_extractor(context).fed(context, feed)
        }
        "Magnetic Flux Exhibitor" => {
            processing::magnetic_flux_exhibitor(context)?.fed(context, unless_exotic)
        }
        "Electric Implosion Compressor" if gt27 => {
            // GTNH 2.7 overclocks on the total EU/t and takes recipes up to one tier above the hatches.
            let voltage = context.power.voltage;
            if context.recipe.energy_usage > voltage.saturating_mul(4) {
                return Err(Error::VoltageTooLow {
                    voltage,
                    required: context.recipe.energy_usage,
                });
            }
            processing::electric_implosion_compressor(context).fed(context, Feed::Total)
        }
        "Electric Implosion Compressor" => processing::electric_implosion_compressor(context),
        "Mega Chemical Reactor" => {
            processing::mega_chemical_reactor(context).fed(context, Feed::Total)
        }
        "Mega Distillation Tower" => context
            .fed(Feed::Total, 256, 1.0, 1.0)
            .unlimited_tier_skips(),
        "Mega Vacuum Freezer" => processing::mega_vacuum_freezer(context).fed(context, Feed::Total),
        "Vacuum Freezer" => context.setup(1, 1.0, 1.0),
        "Large Chemical Reactor" | "Circuit Assembly Line" => context.setup(1, 1.0, 1.0).perfect(),

        "Hyper-Intensity Laser Engraver" => laser_engraver(context, unless_exotic),
        "Pseudostable Black Hole Containment Field" => {
            black_hole_compressor(context, unless_exotic)?
        }
        "Precise Auto-Assembler MT-3662" => {
            let setup = special::precise_auto_assembler(context);
            if gt27 && setup.voltage < context.recipe.energy_usage {
                return Err(Error::VoltageTooLow {
                    voltage: setup.voltage,
                    required: context.recipe.energy_usage,
                });
            }
            setup
        }
        "Component Assembly Line" => special::component_assembly_line(context)?,
        "Neutron Activator" => special::neutron_activator(context),
        "Helioflare Power Forge" => super::godforge::power_forge(context)?,
        "Helioflux Melting Core" => super::godforge::melting_core(context)?,

        "Industrial Bending Machine" | "Industrial Forming Press" => {
            return Err(Error::UnsupportedMachine {
                machine: machine.id.clone(),
                reason: "it was added in GTNH 2.9; use the Industrial Material Press",
            });
        }
        "Industrial Chemical Bath" => {
            return Err(Error::UnsupportedMachine {
                machine: machine.id.clone(),
                reason: "it was added in GTNH 2.9; use the Ore Washing Plant",
            });
        }
        "Industrial Arc Furnace" => {
            return Err(Error::UnsupportedMachine {
                machine: machine.id.clone(),
                reason: "its electrode logic is not modelled yet",
            });
        }
        other => return Err(Error::UnknownMachine(other.to_string())),
    })
}

/// Hyper-Intensity Laser Engraver before 2.9: as many parallels as the laser source has amps. Until GTNH 2.7.3 it is
/// 300% fast without an overclock limit; later 350%, with overclocks up to one tier above the laser source.
fn laser_engraver(context: &Context, feed: Feed) -> Setup {
    let early = !context.pack.at_least(7, 3);
    let feed = if early && !context.pack.at_least(8, 0) {
        Feed::RoundedUp
    } else {
        feed
    };
    let speed = if early { 3.0 } else { 3.5 };
    let setup = context.fed(feed, context.machine.laser_amperage, speed, 0.8);
    match context.machine.laser_tier {
        Some(laser_tier) if !early => {
            setup.max_overclocks((laser_tier as i64 + 1 - context.recipe_tier()).max(0) as u64)
        }
        _ => setup,
    }
}

/// Pseudostable Black Hole Containment Field before 2.9, assumed to run below 20 stability: 32 parallels per tier of
/// its total EU/t (until GTNH 2.7.3 of the summed hatch voltages), 500%, 70% EU, overclocks up to the hatch voltage
/// tier. In 2.7 recipes may be at most one tier above the hatches.
fn black_hole_compressor(context: &Context, feed: Feed) -> Result<Setup, Error> {
    let power = context.power;
    let parallel = if context.pack.at_least(7, 3) {
        32 * gt::tier_extended(power.total()).max(0) as u64
    } else {
        32 * context.tier
    };
    let hatch_tier = gt::tier(power.voltage);
    if !context.pack.at_least(8, 0) && hatch_tier < context.recipe_tier() - 1 {
        return Err(Error::VoltageTooLow {
            voltage: power.voltage,
            required: context.recipe.energy_usage,
        });
    }
    let overclocks = (hatch_tier - context.recipe_tier()).max(0) as u64;
    Ok(context
        .fed(feed, parallel, 5.0, 0.7)
        .max_overclocks(overclocks))
}

/// Multi Smelter in GTNH 2.7: 8 parallels per coil level (2^(coil tier - 1), at most 16) below Trinium coils, then
/// 2^(coil tier - 1). It runs furnace recipes at 512 ticks, and one batch of all its parallels at 4 EU/t, so a
/// parallel costs 4 / parallels EU/t. Its overclocks are counted per batch; rounding up partial batches is not
/// modelled.
fn multi_smelter_27(context: &Context) -> Setup {
    let coil = context.machine.coil_tier;
    let parallel = if gt::coil_heat(coil) < 9000 {
        8 << coil.saturating_sub(1).min(4)
    } else {
        1u64 << coil.saturating_sub(1).min(62)
    };
    let mut setup = context.setup(parallel, 1.0, 1.0 / parallel as f64);
    // 512 instead of the 128 ticks of later versions.
    setup.duration_modifier = 4.0;
    setup.max_tier_skips = None;
    setup
}

impl Setup {
    /// This setup with its power handed over the `feed` way instead.
    fn fed(self, context: &Context, feed: Feed) -> Setup {
        let power = context.fed(feed, 1, 1.0, 1.0);
        Setup {
            voltage: power.voltage,
            amperage: power.amperage,
            amperage_oc: power.amperage_oc,
            ..self
        }
    }
}
