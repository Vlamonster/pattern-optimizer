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

#[cfg(test)]
mod tests {
    use {
        super::*,
        crate::test_support::fixture_dir,
        std::{fs, path::PathBuf},
    };

    /// A recipe folder with the fixture under several version names.
    fn folder(name: &str, versions: &[&str]) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("recipe-optimizer-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        for version in versions {
            fs::copy(
                fixture_dir().join("recipes-test.json"),
                directory.join(format!("recipes-{version}.json")),
            )
            .unwrap();
        }
        fs::write(directory.join("notes.txt"), "not a recipe file").unwrap();
        directory
    }

    #[test]
    fn lists_versions() {
        let library = Library::new(folder("list", &["b", "a"]), 2);
        assert_eq!(library.versions(), ["a", "b"]);
    }

    #[test]
    fn refuses_names_outside_the_folder() {
        let directory = folder("names", &["a"]);
        fs::write(
            directory.parent().unwrap().join("recipes-escape.json"),
            "{}",
        )
        .unwrap();
        let library = Library::new(directory, 2);
        for version in [
            "",
            "../escape",
            "..",
            "a/../a",
            "a\\b",
            "C:a",
            "a b",
            "a\nb",
        ] {
            assert!(
                matches!(library.get(version), Err(Error::UnknownVersion { .. })),
                "{version:?} accepted"
            );
        }
        assert!(matches!(
            library.get("missing"),
            Err(Error::UnknownVersion { available, .. }) if available == ["a"]
        ));
    }

    #[test]
    fn broken_files_are_reported() {
        let directory = folder("broken", &[]);
        fs::write(directory.join("recipes-bad.json"), "{\"machines\": [").unwrap();
        fs::write(directory.join("recipes-empty.json"), "{}").unwrap();
        let library = Library::new(directory, 2);
        assert!(matches!(library.get("bad"), Err(Error::RecipeFile { .. })));
        assert!(
            matches!(library.get("empty"), Err(Error::RecipeFile { reason, .. }) if reason.contains("no GregTech"))
        );
    }

    #[test]
    fn keeps_the_most_recently_used_versions() {
        let library = Library::new(folder("lru", &["a", "b", "c"]), 2);
        let a = library.get("a").unwrap();
        assert!(Arc::ptr_eq(&a, &library.get("a").unwrap()), "cached");
        let b = library.get("b").unwrap();
        library.get("a").unwrap(); // a is now the most recent
        library.get("c").unwrap(); // evicts b
        assert!(Arc::ptr_eq(&a, &library.get("a").unwrap()), "a stayed");
        assert!(
            !Arc::ptr_eq(&b, &library.get("b").unwrap()),
            "b was reloaded"
        );
        assert_eq!(library.loaded.lock().unwrap().len(), 2);
    }
}
