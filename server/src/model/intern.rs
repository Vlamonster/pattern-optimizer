//! Shares equal strings while a recipe file loads: a version repeats the same item ids and names hundreds of
//! thousands of times, and storing each once saves most of its memory.

use {
    serde::{
        Deserializer,
        de::{self, Visitor},
    },
    std::{
        cell::RefCell,
        collections::HashSet,
        fmt,
        hash::{BuildHasherDefault, Hasher},
        sync::Arc,
    },
};

pub type Text = Arc<str>;

/// FNV-1a: the strings come from our own recipe files, so a fast hash without flooding protection is fine.
#[derive(Default)]
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut hash = if self.0 == 0 {
            0xcbf2_9ce4_8422_2325
        } else {
            self.0
        };
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
        self.0 = hash;
    }
}

thread_local! {
    static STRINGS: RefCell<HashSet<Text, BuildHasherDefault<Fnv>>> = RefCell::default();
}

fn share(text: &str) -> Text {
    STRINGS.with(|strings| {
        let mut strings = strings.borrow_mut();
        if let Some(shared) = strings.get(text) {
            return Arc::clone(shared);
        }
        let shared: Text = text.into();
        strings.insert(Arc::clone(&shared));
        shared
    })
}

struct Shared;

impl<'de> Visitor<'de> for Shared {
    type Value = Text;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a string")
    }

    // Borrowed or escaped, the text is only copied when it is new.
    fn visit_str<E: de::Error>(self, text: &str) -> Result<Text, E> {
        Ok(share(text))
    }
}

struct OptionalShared;

impl<'de> Visitor<'de> for OptionalShared {
    type Value = Option<Text>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a string or null")
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<Text>, E> {
        Ok(None)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<Text>, E> {
        Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Option<Text>, D::Error> {
        text(deserializer).map(Some)
    }
}

pub fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Text, D::Error> {
    deserializer.deserialize_str(Shared)
}

pub fn optional_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Text>, D::Error> {
    deserializer.deserialize_option(OptionalShared)
}

/// Forgets the strings of the load that just finished; the recipes keep theirs.
pub fn finish() {
    STRINGS.with(|strings| *strings.borrow_mut() = HashSet::default());
}

#[cfg(test)]
mod tests {
    use {super::*, serde::Deserialize};

    #[derive(Deserialize)]
    struct Item {
        #[serde(deserialize_with = "text")]
        id: Text,
        #[serde(default, deserialize_with = "optional_text")]
        name: Option<Text>,
    }

    #[test]
    fn equal_strings_are_shared() {
        let items: Vec<Item> = serde_json::from_str(
            r#"[{"id": "gregtech:a", "name": null}, {"id": "gregtech:a", "name": "Schön"}, {"id": "b"}]"#,
        )
        .unwrap();
        finish();
        assert!(Arc::ptr_eq(&items[0].id, &items[1].id));
        assert_eq!(&*items[2].id, "b");
        assert_eq!(items[0].name, None);
        assert_eq!(items[1].name.as_deref(), Some("Schön"));
        assert_eq!(items[2].name, None);
    }
}
