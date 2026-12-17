//! Ecologies: the properties of non-agent things and the rules that keep them (SPEC-007).

use std::collections::BTreeMap;

use serde::Deserialize;
use thiserror::Error;

use crate::kinds::{EmptyKindId, KindId, KindRegistry, Look};

/// Why an ecology is invalid, or inconsistent with its kinds.
#[derive(Debug, Clone, Error)]
pub enum EcologyError {
    /// Not TOML, or not the file's shape: a missing, unknown, or mistyped field.
    #[error("invalid file: {0}")]
    Toml(#[from] toml::de::Error),
    #[error(transparent)]
    EmptyKindId(#[from] EmptyKindId),
    #[error("{0} is not in the kind registry")]
    UnknownKind(KindId),
    #[error("{0} is not an item kind")]
    NotItem(KindId),
    #[error("items.{kind}.nutrition must be a finite number of at least 0, but is {value}")]
    NutritionOutOfRange { kind: KindId, value: f64 },
    #[error("maintain names {0}, which has no entry in items")]
    MaintainWithoutItem(KindId),
}

/// The properties of one item kind in an ecology.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemProperties {
    /// Energy an item gives an agent that eats it, before the agent's diet efficiency.
    pub nutrition: f64,
}

/// The properties of the items in an environment and the rules that place them. An ecology
/// sets properties per environment, so the same kind can be worth different amounts in
/// different environments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ecology {
    /// Properties of each item kind the ecology uses.
    pub items: BTreeMap<KindId, ItemProperties>,
    /// The maintain rule: how many items of each kind to keep on the map.
    pub maintain: BTreeMap<KindId, u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EcologyFile {
    #[serde(default)]
    items: BTreeMap<String, ItemProperties>,
    #[serde(default)]
    maintain: BTreeMap<String, u32>,
}

impl Ecology {
    /// Load an ecology from a TOML ecology file and check it against `kinds`.
    pub fn from_toml(source: &str, kinds: &KindRegistry) -> Result<Self, EcologyError> {
        let file: EcologyFile = toml::from_str(source)?;
        let ecology = Self {
            items: file
                .items
                .into_iter()
                .map(|(kind, properties)| Ok((KindId::new(kind)?, properties)))
                .collect::<Result<_, EcologyError>>()?,
            maintain: file
                .maintain
                .into_iter()
                .map(|(kind, count)| Ok((KindId::new(kind)?, count)))
                .collect::<Result<_, EcologyError>>()?,
        };
        ecology.check(kinds)?;
        Ok(ecology)
    }

    /// Check that every kind with properties is an item kind in `kinds`, that every nutrition
    /// is in range, and that the maintain rule names only kinds with properties.
    pub fn check(&self, kinds: &KindRegistry) -> Result<(), EcologyError> {
        for (kind, properties) in &self.items {
            match kinds.get(kind).map(|k| k.look) {
                None => return Err(EcologyError::UnknownKind(kind.clone())),
                Some(Look::Item(_)) => {}
                Some(_) => return Err(EcologyError::NotItem(kind.clone())),
            }
            let value = properties.nutrition;
            if !(value.is_finite() && value >= 0.0) {
                return Err(EcologyError::NutritionOutOfRange {
                    kind: kind.clone(),
                    value,
                });
            }
        }
        if let Some(kind) = self.maintain.keys().find(|k| !self.items.contains_key(*k)) {
            return Err(EcologyError::MaintainWithoutItem(kind.clone()));
        }
        Ok(())
    }
}
