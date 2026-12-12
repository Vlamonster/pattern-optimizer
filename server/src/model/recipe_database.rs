use {
    crate::model::{FurnaceRecipe, GregTechMachine},
    serde::{Deserialize, Serialize},
    std::{
        fmt::{Display, Formatter},
        fs::File,
        io::{BufReader, BufWriter},
        path::Path,
    },
};

/// The recipes the optimizer needs: GregTech machine recipes and furnace recipes.
#[derive(Deserialize, Serialize, Debug, Default)]
pub struct RecipeDatabase {
    /// Recipe maps, each with its recipes.
    pub machines: Vec<GregTechMachine>,

    /// Smelting recipes.
    pub smelting: Vec<FurnaceRecipe>,
}

/// A recipe file: either a database written by `convert`, or a raw RecEx export with all its `sources`.
#[derive(Deserialize)]
struct RecipeFile {
    #[serde(default)]
    machines: Vec<GregTechMachine>,
    #[serde(default)]
    smelting: Vec<FurnaceRecipe>,
    #[serde(default)]
    sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Source {
    #[serde(rename = "gregtech")]
    GregTech { machines: Vec<GregTechMachine> },
    #[serde(rename = "smelting")]
    Smelting { recipes: Vec<FurnaceRecipe> },
    #[serde(other)]
    Other,
}

impl RecipeDatabase {
    /// Reads a recipe file, either format.
    pub fn load(path: &Path) -> Result<RecipeDatabase, String> {
        let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let file: RecipeFile = serde_json::from_reader(BufReader::new(file))
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut database = RecipeDatabase {
            machines: file.machines,
            smelting: file.smelting,
        };
        for source in file.sources {
            match source {
                Source::GregTech { machines } => database.machines.extend(machines),
                Source::Smelting { recipes } => database.smelting.extend(recipes),
                Source::Other => {}
            }
        }
        if database.machines.is_empty() {
            return Err(format!("{}: no GregTech recipes found", path.display()));
        }
        Ok(database)
    }

    /// Writes the database in the compact format, without the RecEx sources the optimizer does not use.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let file = File::create(path).map_err(|error| format!("{}: {error}", path.display()))?;
        serde_json::to_writer(BufWriter::new(file), self)
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

impl Display for RecipeDatabase {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let recipes: usize = self
            .machines
            .iter()
            .map(|machine| machine.recipes.len())
            .sum();
        write!(
            f,
            "{} recipe maps with {recipes} recipes, {} smelting recipes",
            self.machines.len(),
            self.smelting.len()
        )
    }
}
