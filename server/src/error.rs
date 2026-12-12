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
    /// The pattern has no inputs or no outputs, so it cannot identify a recipe.
    EmptyPattern,
    /// The server already serves its maximum number of connections.
    Busy(usize),
    /// A bug in the optimizer; the message says where.
    Internal(String),
}

impl Error {
    /// A stable identifier of the kind of error, sent to the client next to the message.
    pub fn code(&self) -> &'static str {
        match self {
            Error::InvalidRequest(_) => "invalid_request",
            Error::UnknownVersion { .. } => "unknown_version",
            Error::RecipeFile { .. } => "recipe_file",
            Error::MachineNotFound => "machine_not_found",
            Error::RecipeNotFound => "recipe_not_found",
            Error::UnknownMachine(_) => "unknown_machine",
            Error::UnsupportedMachine { .. } => "unsupported_machine",
            Error::InvalidConfiguration(_) => "invalid_configuration",
            Error::NotEnoughEnergy { .. } => "not_enough_energy",
            Error::VoltageTooLow { .. } => "voltage_too_low",
            Error::NotEnoughHeat { .. } => "not_enough_heat",
            Error::TierTooLow { .. } => "tier_too_low",
            Error::IncompleteRecipe(_) => "incomplete_recipe",
            Error::EmptyPattern => "empty_pattern",
            Error::Busy(_) => "busy",
            Error::Internal(_) => "internal",
        }
    }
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
            Error::MachineNotFound => write!(
                f,
                "None of the machine's recipe maps exist in this recipe version; check `recipes` in machines.lua"
            ),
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
                "Not enough energy. Provided: {provided} EU/t, Required: {required} EU/t"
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
            Error::EmptyPattern => write!(
                f,
                "The pattern has no inputs or no outputs, so it does not identify a recipe"
            ),
            Error::Busy(max) => write!(
                f,
                "The server is busy ({max} connections open); try again later"
            ),
            Error::Internal(reason) => write!(f, "Internal error in the optimizer: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Error;

    fn all() -> Vec<Error> {
        vec![
            Error::InvalidRequest("x".into()),
            Error::UnknownVersion {
                version: "x".into(),
                available: vec!["a".into(), "b".into()],
            },
            Error::RecipeFile {
                version: "x".into(),
                reason: "y".into(),
            },
            Error::MachineNotFound,
            Error::RecipeNotFound,
            Error::UnknownMachine("x".into()),
            Error::UnsupportedMachine {
                machine: "x".into(),
                reason: "y",
            },
            Error::InvalidConfiguration("x".into()),
            Error::NotEnoughEnergy {
                provided: 1,
                required: 2,
            },
            Error::VoltageTooLow {
                voltage: 1,
                required: 2,
            },
            Error::NotEnoughHeat {
                provided: 1,
                required: 2,
            },
            Error::TierTooLow {
                what: "Glass",
                provided: 1,
                required: 2,
            },
            Error::IncompleteRecipe("x".into()),
            Error::EmptyPattern,
            Error::Busy(3),
            Error::Internal("x".into()),
        ]
    }

    #[test]
    fn codes_are_unique_and_stable() {
        let codes: Vec<&str> = all().iter().map(Error::code).collect();
        let mut unique = codes.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), codes.len(), "{codes:?}");
        assert!(
            codes
                .iter()
                .all(|code| code.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        );
    }

    #[test]
    fn messages_explain_the_problem() {
        for error in all() {
            let message = error.to_string();
            assert!(
                !message.is_empty() && !message.contains('\n'),
                "{message:?}"
            );
        }
        let energy = Error::NotEnoughEnergy {
            provided: 30,
            required: 120,
        }
        .to_string();
        assert!(energy.contains("30") && energy.contains("120"), "{energy}");
        let versions = Error::UnknownVersion {
            version: "9".into(),
            available: vec!["2.9.2".into()],
        }
        .to_string();
        assert!(versions.contains("2.9.2"), "{versions}");
    }
}
