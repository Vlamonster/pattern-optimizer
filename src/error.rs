use std::fmt::{Display, Formatter};

/// Everything that can go wrong while answering a request.
///
/// Each error is reported back to the client as `{"error": "<message>"}`; the connection stays open.
#[derive(Debug)]
pub enum Error {
    /// The request is not valid JSON or does not have the expected fields.
    InvalidRequest(String),
    /// No recipe file exists for the requested version.
    UnknownVersion {
        version: String,
        available: Vec<String>,
    },
    /// The recipe file exists but could not be read or parsed.
    RecipeFile { version: String, reason: String },
    /// None of the machine's recipe maps exist in the recipe file.
    MachineNotFound,
    /// No recipe of the machine's recipe maps matches the pattern.
    RecipeNotFound,
    /// The machine id is not one the optimizer knows.
    UnknownMachine(String),
    /// The machine is known, but its logic is not modelled.
    UnsupportedMachine {
        machine: String,
        reason: &'static str,
    },
    /// The machine configuration is missing a value or has an impossible one.
    InvalidConfiguration(String),
    /// The machine cannot supply the EU/t the recipe needs.
    NotEnoughEnergy { provided: u64, required: u64 },
    /// The recipe's voltage is more tiers above the machine's voltage than the machine allows.
    VoltageTooLow { voltage: u64, required: u64 },
    /// The machine is not hot enough for the recipe.
    NotEnoughHeat { provided: i64, required: i64 },
    /// The recipe tier is above what the machine's glass or casings allow.
    TierTooLow {
        what: &'static str,
        provided: i64,
        required: i64,
    },
    /// The recipe contains an item the pattern cannot hold, e.g. an entry without a registry id.
    IncompleteRecipe(String),
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::InvalidRequest(reason) => write!(f, "Invalid request: {reason}"),
            Error::UnknownVersion { version, available } => write!(
                f,
                "Unknown recipe version '{version}'. Available: {}",
                available.join(", ")
            ),
            Error::RecipeFile { version, reason } => write!(
                f,
                "Could not load the recipes for version '{version}': {reason}"
            ),
            Error::MachineNotFound => write!(f, "Machine not found"),
            Error::RecipeNotFound => write!(f, "Recipe not found for the given inputs"),
            Error::UnknownMachine(machine) => write!(f, "Unknown machine '{machine}'"),
            Error::UnsupportedMachine { machine, reason } => {
                write!(f, "Machine '{machine}' is not supported: {reason}")
            }
            Error::InvalidConfiguration(reason) => {
                write!(f, "Invalid machine configuration: {reason}")
            }
            Error::NotEnoughEnergy { provided, required } => write!(
                f,
                "Not enough energy. Provided: {provided}, Required: {required}"
            ),
            Error::VoltageTooLow { voltage, required } => write!(
                f,
                "Voltage too low. Provided: {voltage} EU/t, Recipe: {required} EU/t"
            ),
            Error::NotEnoughHeat { provided, required } => write!(
                f,
                "Not enough heat. Provided: {provided}K, Required: {required}K"
            ),
            Error::TierTooLow {
                what,
                provided,
                required,
            } => write!(
                f,
                "{what} tier too low. Provided: {provided}, Required: {required}"
            ),
            Error::IncompleteRecipe(reason) => {
                write!(f, "The recipe cannot be patterned: {reason}")
            }
        }
    }
}

impl std::error::Error for Error {}
