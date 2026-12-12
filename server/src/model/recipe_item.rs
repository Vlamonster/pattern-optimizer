use {
    crate::model::intern::{self, Text},
    serde::{Deserialize, Serialize},
    std::fmt::{Display, Formatter},
};

/// An item in a recipe, including amount, metadata, and optional NBT.
#[derive(Deserialize, Serialize, Debug, Clone)]
#[allow(unused)]
pub struct RecipeItem {
    /// Localized name of the item.
    #[serde(
        rename = "lN",
        default,
        deserialize_with = "intern::optional_text",
        skip_serializing_if = "Option::is_none"
    )]
    pub localized_name: Option<Text>,

    /// Optional item registry ID.
    #[serde(
        rename = "id",
        default,
        deserialize_with = "intern::optional_text",
        skip_serializing_if = "Option::is_none"
    )]
    pub id: Option<Text>,

    /// Item quantity.
    #[serde(rename = "a")]
    pub amount: u64,

    /// Metadata (e.g. damage value).
    #[serde(rename = "m")]
    pub meta: u64,

    /// Optional NBT data.
    #[serde(
        rename = "nbt",
        default,
        deserialize_with = "intern::optional_text",
        skip_serializing_if = "Option::is_none"
    )]
    pub nbt: Option<Text>,
}

impl Display for RecipeItem {
    #[rustfmt::skip]
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Name:            {}", self.localized_name.as_deref().unwrap_or("None"))?;
        writeln!(f, "ID:              {}", self.id.as_deref().unwrap_or("None"))?;
        writeln!(f, "Amount:          {}", self.amount)?;
        writeln!(f, "Meta:            {}", self.meta)?;
        writeln!(f, "NBT:             {}", self.nbt.as_deref().unwrap_or("None"))
    }
}
