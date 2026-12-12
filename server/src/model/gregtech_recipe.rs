use {
    crate::model::{FurnaceRecipe, RecipeFluid, RecipeItem},
    itertools::Itertools,
    serde::{Deserialize, Deserializer, Serialize},
    std::fmt::{Display, Formatter},
};

/// A machine processing recipe, including inputs, outputs, and processing details.
#[derive(Deserialize, Serialize, Debug, Clone)]
#[allow(unused)]
pub struct GregTechRecipe {
    /// Whether the recipe is enabled.
    #[serde(rename = "en")]
    pub enabled: bool,

    /// Duration in ticks.
    #[serde(rename = "dur", deserialize_with = "magnitude")]
    pub duration: u64,

    /// Energy usage per tick (EU/t).
    #[serde(rename = "eut", deserialize_with = "magnitude")]
    pub energy_usage: u64,

    /// Special parameter for custom logic.
    #[serde(rename = "sp")]
    pub special: isize,

    /// Required item inputs.
    #[serde(rename = "iI")]
    pub item_inputs: Box<[RecipeItem]>,

    /// Required fluid inputs.
    #[serde(rename = "fI")]
    pub fluid_inputs: Box<[RecipeFluid]>,

    /// Produced item outputs.
    #[serde(rename = "iO")]
    pub item_outputs: Box<[RecipeItem]>,

    /// Produced fluid outputs.
    #[serde(rename = "fO")]
    pub fluid_outputs: Box<[RecipeFluid]>,
}

impl Display for GregTechRecipe {
    #[rustfmt::skip]
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Enabled:         {}", self.enabled)?;
        writeln!(f, "Duration:        {} ticks", self.duration)?;
        writeln!(f, "Energy Usage:    {} EU/t", self.energy_usage)?;
        writeln!(f, "Special:         {}", self.special)?;
        writeln!(f, "Item Inputs:   \n{}", self.item_inputs.iter().map(|item| format!("-{item}")).join("\n"))?;
        writeln!(f, "Fluid Inputs:  \n{}", self.fluid_inputs.iter().map(|fluid| format!("-{fluid}")).join("\n"))?;
        writeln!(f, "Item Outputs:  \n{}", self.item_outputs.iter().map(|item| format!("-{item}")).join("\n"))?;
        writeln!(f, "Fluid Outputs: \n{}", self.fluid_outputs.iter().map(|fluid| format!("-{fluid}")).join("\n"))
    }
}

impl From<&FurnaceRecipe> for GregTechRecipe {
    fn from(recipe: &FurnaceRecipe) -> Self {
        GregTechRecipe {
            enabled: true,
            // The Multi Smelter's values (`MTEMultiFurnace.RECIPE_DURATION` and `RECIPE_EUT`).
            duration: 128,
            energy_usage: 4,
            special: 0,
            item_inputs: Box::new([recipe.input.clone()]),
            item_outputs: Box::new([recipe.output.clone()]),
            fluid_inputs: Box::default(),
            fluid_outputs: Box::default(),
        }
    }
}

/// Some exports have negative durations (and generator recipes negative EU/t); only the magnitude matters here.
fn magnitude<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    i64::deserialize(deserializer).map(i64::unsigned_abs)
}
