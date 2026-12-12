use {
    crate::{error::Error, model::RecipeDatabase},
    std::{
        path::PathBuf,
        sync::{Arc, Mutex},
    },
};

/// The recipe files in a directory, `recipes-<version>.json`, each loaded on first use.
///
/// A loaded version takes a few hundred MB, so at most `max_loaded` stay in memory; the least recently used one is
/// dropped to make room (requests still using it keep their copy until they finish).
pub struct Library {
    directory: PathBuf,
    max_loaded: usize,
    /// Loaded versions, least recently used first.
    loaded: Mutex<Vec<(String, Arc<RecipeDatabase>)>>,
}

impl Library {
    pub fn new(directory: PathBuf, max_loaded: usize) -> Self {
        Library {
            directory,
            max_loaded: max_loaded.max(1),
            loaded: Mutex::new(Vec::new()),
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

        // A poisoned lock only means another thread panicked while loading; the list itself is still usable.
        let mut loaded = self
            .loaded
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(index) = loaded.iter().position(|(name, _)| name == version) {
            let entry = loaded.remove(index);
            let database = Arc::clone(&entry.1);
            loaded.push(entry);
            return Ok(database);
        }
        while loaded.len() >= self.max_loaded {
            let (dropped, _) = loaded.remove(0);
            crate::log!("unloading recipes for {dropped}");
        }
        crate::log!("loading recipes for {version} from {}", path.display());
        let database = RecipeDatabase::load(&path).map_err(|reason| Error::RecipeFile {
            version: version.to_string(),
            reason,
        })?;
        crate::log!("loaded {version}: {database}");
        let database = Arc::new(database);
        loaded.push((version.to_string(), Arc::clone(&database)));
        Ok(database)
    }
}
