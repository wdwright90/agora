//! Agent definitions: the capabilities an agent is spawned with (SPEC-008).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::diet::Diet;

/// Why an agent file could not be loaded.
#[derive(Debug, Clone, Error)]
pub enum AgentDefinitionError {
    /// Not TOML, or not the file's shape: an unknown capability or field, or a missing or
    /// mistyped one. The message names the supported capabilities or fields.
    #[error("invalid file: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("{capability}.{field} must be a finite number of at least 0, but is {value}")]
    OutOfRange {
        capability: &'static str,
        field: &'static str,
        value: f64,
    },
    #[error("diet {0:?} does not exist")]
    UnknownDiet(String),
    #[error("a diet needs a metabolism to eat with")]
    DietWithoutMetabolism,
}

/// The capabilities an agent is spawned with. Each one is optional, and an agent without a
/// capability does not have it: nothing is filled in by default.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgentDefinition {
    /// Energy that decays each step and is spent by effort; the agent starves at 0.
    pub metabolism: Option<Metabolism>,
    /// What the agent can eat. Requires a metabolism.
    pub diet: Option<Arc<Diet>>,
}

/// An agent's energy accounting. Energy runs from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metabolism {
    /// Energy lost every step.
    pub decay: f64,
    /// Energy lost per unit of effort spent by actions.
    pub rate: f64,
}

/// The diet capability in an agent file: the ID of a diet file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DietCapability {
    id: String,
}

/// An agent file. Each table is one capability; serializing a value with every capability
/// present lists every supported table and field.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    metabolism: Option<Metabolism>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diet: Option<DietCapability>,
}

impl AgentDefinition {
    /// Load a definition from a TOML agent file and check its values. A diet is looked up by
    /// ID in `diets`, which were loaded already.
    pub fn from_toml(
        source: &str,
        diets: &BTreeMap<String, Arc<Diet>>,
    ) -> Result<Self, AgentDefinitionError> {
        let file: AgentFile = toml::from_str(source)?;
        let diet = file
            .diet
            .map(|DietCapability { id }| {
                diets
                    .get(&id)
                    .cloned()
                    .ok_or(AgentDefinitionError::UnknownDiet(id))
            })
            .transpose()?;
        let definition = Self {
            metabolism: file.metabolism,
            diet,
        };
        definition.check()?;
        Ok(definition)
    }

    /// The definition as a TOML agent file, naming its diet by ID.
    pub fn to_toml(&self) -> String {
        toml::to_string(&AgentFile {
            metabolism: self.metabolism,
            diet: self.diet.as_ref().map(|diet| DietCapability {
                id: diet.id.clone(),
            }),
        })
        .expect("agent definitions serialize")
    }

    /// Check that every value is in range and that a diet comes with a metabolism.
    /// [`from_toml`](Self::from_toml) checks the definitions it loads; a definition built in
    /// code should be checked before it is used. A diet's own values are checked when it is
    /// loaded ([`Diet::check`]).
    pub fn check(&self) -> Result<(), AgentDefinitionError> {
        if let Some(Metabolism { decay, rate }) = self.metabolism {
            non_negative("metabolism", "decay", decay)?;
            non_negative("metabolism", "rate", rate)?;
        }
        if self.diet.is_some() && self.metabolism.is_none() {
            return Err(AgentDefinitionError::DietWithoutMetabolism);
        }
        Ok(())
    }
}

fn non_negative(
    capability: &'static str,
    field: &'static str,
    value: f64,
) -> Result<(), AgentDefinitionError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(AgentDefinitionError::OutOfRange {
            capability,
            field,
            value,
        })
    }
}
