use {
    crate::{
        error::Error,
        model::{GregTechRecipe, RecipeDatabase},
        request::{MachineConfiguration, RequestItem},
    },
    itertools::Itertools,
    serde::Deserialize,
    std::{
        fmt::{Display, Formatter},
        ops::{BitAnd, BitOr},
    },
};

/// Represents a crafting or processing request sent by the client to the server.
#[derive(Deserialize, Debug)]
#[allow(unused)]
pub struct OptimizationRequest {
    /// The version to use for recipes.
    #[serde(rename = "version", default = "default_version")]
    pub version: String,

    /// The name of the machine that should process the pattern.
    #[serde(rename = "machine")]
    pub machine: MachineConfiguration,

    /// The number of ticks to run the machine for at least.
    #[serde(rename = "ticks")]
    pub ticks: u64,

    /// Indicates whether patterning non-consumed items should be skipped.
    #[serde(rename = "skip", default)]
    pub skip: bool,

    /// Indicates whether missing outputs should be restored.
    #[serde(rename = "restore", default)]
    pub restore: bool,

    /// If present, skips optimization and patterns `multiplier` times the base recipe.
    #[serde(rename = "multiplier")]
    pub multiplier: Option<u64>,

    /// A list of input `Item`s required for the recipe.
    #[serde(rename = "inputs")]
    pub inputs: Vec<RequestItem>,

    /// A list of expected output `Item`s.
    #[serde(rename = "outputs")]
    pub outputs: Vec<RequestItem>,
}

fn default_version() -> String {
    "2.7.3".into()
}

impl OptimizationRequest {
    fn matches(&self, recipe: &GregTechRecipe) -> bool {
        self.inputs
            .iter()
            .all(|request_item| {
                recipe
                    .item_inputs
                    .iter()
                    .any(|recipe_item| request_item == recipe_item)
                    .bitor(
                        recipe
                            .fluid_inputs
                            .iter()
                            .any(|recipe_fluid| request_item == recipe_fluid),
                    )
            })
            .bitand(self.outputs.iter().all(|request_item| {
                recipe
                    .item_outputs
                    .iter()
                    .any(|recipe_item| request_item == recipe_item)
                    .bitor(
                        recipe
                            .fluid_outputs
                            .iter()
                            .any(|recipe_fluid| request_item == recipe_fluid),
                    )
            }))
    }

    /// Whether every input the recipe consumes is in the pattern, so the pattern is that recipe and not just a
    /// part of it.
    fn covers(&self, recipe: &GregTechRecipe) -> bool {
        recipe
            .item_inputs
            .iter()
            .filter(|item| item.amount > 0)
            .all(|item| self.inputs.iter().any(|input| input == item))
            && recipe
                .fluid_inputs
                .iter()
                .all(|fluid| self.inputs.iter().any(|input| input == fluid))
    }

    /// The recipe the pattern describes, with the name of the recipe map it was found in.
    ///
    /// Of the recipes whose ingredients include the pattern's, the best is taken: first one whose consumed inputs
    /// are all in the pattern, then an enabled one, then the first found.
    pub fn query(
        &self,
        recipe_database: &RecipeDatabase,
    ) -> Result<(String, GregTechRecipe), Error> {
        if self.inputs.is_empty() || self.outputs.is_empty() {
            return Err(Error::EmptyPattern);
        }

        let smelting: Vec<GregTechRecipe> = if self
            .machine
            .recipes
            .iter()
            .any(|map| map == "Multi Smelter")
        {
            recipe_database
                .smelting
                .iter()
                .map(GregTechRecipe::from)
                .collect()
        } else {
            Vec::new()
        };
        let maps = recipe_database
            .machines
            .iter()
            .filter(|machine| self.machine.recipes.contains(&machine.name))
            .map(|machine| (machine.name.as_str(), &machine.recipes[..]));
        let maps: Vec<(&str, &[GregTechRecipe])> = (!smelting.is_empty())
            .then_some(("Multi Smelter", &smelting[..]))
            .into_iter()
            .chain(maps)
            .collect();
        if maps.is_empty() {
            return Err(Error::MachineNotFound);
        }

        let mut best: Option<(u8, &str, &GregTechRecipe)> = None;
        for (map, recipes) in maps {
            for recipe in recipes.iter().filter(|recipe| self.matches(recipe)) {
                let rank = u8::from(self.covers(recipe)) * 2 + u8::from(recipe.enabled);
                if best.is_none_or(|(best_rank, ..)| rank > best_rank) {
                    best = Some((rank, map, recipe));
                    if rank == 3 {
                        return Ok((map.to_string(), recipe.clone()));
                    }
                }
            }
        }
        best.map(|(_, map, recipe)| (map.to_string(), recipe.clone()))
            .ok_or(Error::RecipeNotFound)
    }
}

impl Display for OptimizationRequest {
    #[rustfmt::skip]
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Version:                    {}", self.version)?;
        writeln!(f, "Machine:                  \n{}", self.machine)?;
        writeln!(f, "Ticks:                      {}", self.ticks)?;
        writeln!(f, "Skip NCs:                   {}", self.skip)?;
        writeln!(f, "Restore Missing:            {}", self.restore)?;
        writeln!(f, "Multiplier:                 {}", self.multiplier.as_ref().map_or("None".into(), u64::to_string))?;
        writeln!(f, "Inputs:                   \n{}", self.inputs.iter().join("\n------------------------------------------------------\n"))?;
        writeln!(f, "Outputs:                  \n{}", self.outputs.iter().join("\n------------------------------------------------------\n"))
    }
}
