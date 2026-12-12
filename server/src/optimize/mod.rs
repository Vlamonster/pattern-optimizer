pub mod optimized_item;
pub mod optimized_pattern;

use {
    crate::{
        error::Error,
        gt::Setup,
        machines,
        model::{GregTechRecipe, RecipeFluid, RecipeItem},
        request::OptimizationRequest,
    },
    std::collections::HashMap,
};
pub use {optimized_item::OptimizedItem, optimized_pattern::OptimizedPattern};

/// Wildcard value for item metadata (matches any damage/meta).
pub const WILDCARD: u64 = (1 << 15) - 1;

/// Pattern amounts are stored as Java ints.
const MAX_AMOUNT: u64 = i32::MAX as u64;

/// How many times the recipe to pattern, the parallels per run, and the expected duration in ticks.
#[derive(Debug, PartialEq, Eq)]
pub struct Batch {
    pub multiplier: u64,
    pub parallel: u64,
    pub ticks: u64,
}

/// Sizes the pattern so the machine works for about `request.ticks` ticks in whole runs, within the input bus and
/// hatch capacities.
pub fn batch(
    request: &OptimizationRequest,
    map: &str,
    recipe: &GregTechRecipe,
) -> Result<Batch, Error> {
    let setup = machines::setup(&request.machine, map, recipe)?;
    let full = setup.run(recipe.energy_usage, recipe.duration, u64::MAX)?;

    let runs = match request.ticks {
        0 => 1,
        ticks => ((ticks as f64 / full.ticks as f64).round() as u64).max(1),
    };
    let wanted = request
        .multiplier
        .unwrap_or(full.parallel.saturating_mul(runs));
    let multiplier = wanted.min(capacity(request, recipe)).max(1);

    if request.multiplier.is_some() || multiplier == wanted {
        let runs = multiplier.div_ceil(full.parallel);
        return Ok(Batch {
            multiplier,
            parallel: full.parallel,
            ticks: runs * full.ticks,
        });
    }
    // Capped below what the machine could do: fewer parallels may run faster.
    expected(&setup, recipe, multiplier)
}

fn expected(setup: &Setup, recipe: &GregTechRecipe, multiplier: u64) -> Result<Batch, Error> {
    let run = setup.run(recipe.energy_usage, recipe.duration, multiplier)?;
    let runs = multiplier.div_ceil(run.parallel);
    Ok(Batch {
        multiplier,
        parallel: run.parallel,
        ticks: runs * run.ticks,
    })
}

/// The largest multiplier whose inputs fit the input bus slots and fluid hatches, and whose amounts fit in a pattern.
fn capacity(request: &OptimizationRequest, recipe: &GregTechRecipe) -> u64 {
    let amounts = recipe
        .item_inputs
        .iter()
        .chain(&recipe.item_outputs)
        .map(|item| item.amount);
    let fluid_amounts = recipe
        .fluid_inputs
        .iter()
        .chain(&recipe.fluid_outputs)
        .map(|fluid| fluid.amount);
    let mut limit = amounts
        .chain(fluid_amounts)
        .map(|amount| MAX_AMOUNT / amount.max(1))
        .min()
        .unwrap_or(MAX_AMOUNT);

    if let Some(capacity) = request.machine.fluid_capacity {
        for fluid in &recipe.fluid_inputs {
            limit = limit.min(capacity / fluid.amount.max(1));
        }
    }
    if let Some(slots) = request.machine.input_slots {
        let consumed: Vec<(u64, u64)> = recipe
            .item_inputs
            .iter()
            .filter(|item| item.amount > 0)
            .map(|item| (item.amount, stack_size(request, item)))
            .collect();
        let slots_needed = |multiplier: u64| -> u64 {
            consumed
                .iter()
                .map(|(amount, stack)| (amount * multiplier).div_ceil(*stack))
                .sum()
        };
        // Largest multiplier that fits, by bisection: slots needed only grow with the multiplier.
        let (mut low, mut high) = (0, limit);
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            if slots_needed(middle) <= slots {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        limit = low;
    }
    limit
}

/// Stack size of a recipe input, from the matching pattern entry; 64 when the pattern does not show it.
fn stack_size(request: &OptimizationRequest, item: &RecipeItem) -> u64 {
    request
        .inputs
        .iter()
        .find(|input| *input == item)
        .map_or(64, |input| input.max_size.max(1))
}

/// The pattern for `batch.multiplier` times `recipe`.
pub fn pattern(
    request: &OptimizationRequest,
    recipe: &GregTechRecipe,
    batch: &Batch,
) -> Result<OptimizedPattern, Error> {
    let factor = batch.multiplier;

    // Wildcard inputs keep the wildcard, also where the same item appears with a specific meta.
    let wildcards: HashMap<&str, u64> = recipe
        .item_inputs
        .iter()
        .filter(|input| input.meta == WILDCARD)
        .filter_map(|input| Some((input.id.as_deref()?, input.meta)))
        .collect();

    let item = |item: &RecipeItem, meta: u64| -> Result<OptimizedItem, Error> {
        let id = item.id.as_deref().map(str::to_string).ok_or_else(|| {
            let name = item.localized_name.as_deref().unwrap_or("an unnamed item");
            Error::IncompleteRecipe(format!("{name} has no registry id"))
        })?;
        Ok(OptimizedItem {
            ln: item.localized_name.as_deref().unwrap_or(&id).to_string(),
            id,
            amount: (item.amount * factor).max(1),
            meta,
            nbt: item.nbt.as_deref().unwrap_or_default().to_string(),
            fluid: None,
        })
    };
    let fluid = |fluid: &RecipeFluid| OptimizedItem {
        id: "ae2fc:fluid_drop".to_string(),
        ln: fluid.localized_name.to_string(),
        amount: fluid.amount * factor,
        meta: 0,
        nbt: format!("{{Fluid: \"{}\"}}", fluid.id),
        fluid: Some(fluid.id.to_string()),
    };

    let mut inputs = Vec::new();
    for input in recipe
        .item_inputs
        .iter()
        .filter(|input| !request.skip || input.amount > 0)
    {
        let meta = input
            .id
            .as_deref()
            .and_then(|id| wildcards.get(id))
            .copied()
            .unwrap_or(input.meta);
        inputs.push(item(input, meta)?);
    }
    inputs.extend(recipe.fluid_inputs.iter().map(fluid));

    let mut outputs = Vec::new();
    for output in &recipe.item_outputs {
        if request.restore || request.outputs.iter().any(|requested| requested == output) {
            outputs.push(item(output, output.meta)?);
        }
    }
    for output in &recipe.fluid_outputs {
        if request.restore || request.outputs.iter().any(|requested| requested == output) {
            outputs.push(fluid(output));
        }
    }

    Ok(OptimizedPattern {
        inputs,
        outputs,
        duration: batch.ticks,
        multiplier: factor,
        parallel: batch.parallel,
    })
}
