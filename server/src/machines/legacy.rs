//! The GT++ and BartWorks controllers that GTNH 2.9 replaced. Existing ones keep working with their old numbers,
//! often under the same name as their replacement; machines.lua marks them with `legacy = true`.

use {
    super::{Context, processing},
    crate::gt::Setup,
};

/// Machines that only exist as legacy controllers, whatever machines.lua says.
pub fn always_legacy(id: &str) -> bool {
    matches!(
        id,
        "Industrial Material Press"
            | "High Current Industrial Arc Furnace"
            | "Large Sifter Control Block"
    )
}

/// The legacy version of machine `id`, or `None` when it has none.
pub fn setup(id: &str, context: &Context) -> Option<Setup> {
    let tier = context.tier;
    let machine = context.machine;
    Some(match id {
        // Bending Machine and Forming Press in one.
        "Industrial Material Press" => context.setup(4 * tier, 6.0, 1.0),
        "Industrial Extrusion Machine" => context.setup(4 * tier, 3.5, 1.0),
        "Industrial Wire Factory" => context.setup(4 * tier, 3.0, 0.75),
        // `tier` is the anvil tier.
        "Industrial Sledgehammer" => context.setup(8 * machine.tier * tier, 2.0, 1.0),
        "Industrial Cutting Factory" => context.setup(4 * tier, 3.0, 0.75),
        "Industrial Maceration Stack" => {
            let per_tier = if machine.tier >= 2 { 8 } else { 2 };
            context.setup(per_tier * tier.max(1), 1.6, 1.0)
        }
        "Industrial Mixing Machine" => context.setup(8 * tier, 3.5, 1.0),
        "Industrial Centrifuge" => context.setup(6 * tier, 2.25, 0.9),
        "Industrial Electrolyzer" => context.setup(2 * tier, 2.8, 0.9),
        // Ore washer, simple washer and chemical bath in one.
        "Ore Washing Plant" => context.setup(4 * tier, 5.0, 1.0),
        "Large Sifter" | "Large Sifter Control Block" => context.setup(4 * tier, 5.0, 0.75),
        "Large Thermal Refinery" => context.setup(8 * tier, 2.5, 0.8),
        // GT++'s advanced vacuum freezer.
        "Cryogenic Freezer" => context.setup(8, 2.2, 0.9),
        // `tier` is the casing tier: 1 = Heat Resistant, 2 = Heat Proof.
        "Industrial Coke Oven" => context.setup(
            6 + 12 * machine.tier,
            1.0,
            (100.0 - 4.0 * tier as f64) / 100.0,
        ),
        "High Current Industrial Arc Furnace" => context.setup(machine.width * tier, 3.5, 1.0),
        "Electric Implosion Compressor" => processing::electric_implosion_compressor(context),
        "Mega Chemical Reactor" => processing::mega_chemical_reactor(context),
        "Mega Distillation Tower" => context.setup(256, 1.0, 1.0).unlimited_tier_skips(),
        _ => return None,
    })
}
