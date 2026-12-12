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

    /// The recipe the pattern describes, with the name of the recipe map it was found in.
    ///
    /// Enabled recipes are preferred over disabled ones with the same inputs and outputs.
    pub fn query(
        &self,
        recipe_database: &RecipeDatabase,
    ) -> Result<(String, GregTechRecipe), Error> {
        let mut machine_present = false;
        let mut disabled = None;

        if self
            .machine
            .recipes
            .iter()
            .any(|map| map == "Multi Smelter")
        {
            machine_present = true;
            let smelting = recipe_database.smelting.iter().map(GregTechRecipe::from);
            if let Some(recipe) = smelting.into_iter().find(|recipe| self.matches(recipe)) {
                return Ok(("Multi Smelter".to_string(), recipe));
            }
        }

        for machine in &recipe_database.machines {
            if !self.machine.recipes.contains(&machine.name) {
                continue;
            }
            machine_present = true;
            for recipe in machine.recipes.iter().filter(|recipe| self.matches(recipe)) {
                if recipe.enabled {
                    return Ok((machine.name.clone(), recipe.clone()));
                }
                disabled.get_or_insert_with(|| (machine.name.clone(), recipe.clone()));
            }
        }

        match disabled {
            Some(found) => Ok(found),
            None if machine_present => Err(Error::RecipeNotFound),
            None => Err(Error::MachineNotFound),
        }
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
