use {
    crate::{error::Error, model::RecipeDatabase},
    std::{
        collections::HashMap,
        path::PathBuf,
        sync::{Arc, Mutex},
    },
};

/// The recipe files in a directory, `recipes-<version>.json`, each loaded on first use.
pub struct Library {
    directory: PathBuf,
    loaded: Mutex<HashMap<String, Arc<RecipeDatabase>>>,
}

impl Library {
    pub fn new(directory: PathBuf) -> Self {
        Library {
            directory,
            loaded: Mutex::new(HashMap::new()),
        }
    }

    /// The versions that have a recipe file.
    pub fn versions(&self) -> Vec<String> {
        let mut versions: Vec<String> = std::fs::read_dir(&self.directory)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                Some(
                    name.strip_prefix("recipes-")?
                        .strip_suffix(".json")?
                        .to_string(),
                )
            })
            .collect();
        versions.sort();
        versions
    }

    /// The recipes of `version`, loading them if this is the first request for it.
    pub fn get(&self, version: &str) -> Result<Arc<RecipeDatabase>, Error> {
        let valid = !version.is_empty()
            && version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            && !version.contains("..");
        let path = self.directory.join(format!("recipes-{version}.json"));
        if !valid || !path.is_file() {
            return Err(Error::UnknownVersion {
                version: version.to_string(),
                available: self.versions(),
            });
        }

        // A poisoned lock only means another thread panicked while loading; the map itself is still usable.
        let mut loaded = self
            .loaded
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(database) = loaded.get(version) {
            return Ok(Arc::clone(database));
        }
        println!("Loading recipes for {version} from {}", path.display());
        let database = RecipeDatabase::load(&path).map_err(|reason| Error::RecipeFile {
            version: version.to_string(),
            reason,
        })?;
        println!("Loaded {version}: {database}");
        let database = Arc::new(database);
        loaded.insert(version.to_string(), Arc::clone(&database));
        Ok(database)
    }
}
