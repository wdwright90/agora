//! Diets: which item kinds an agent can eat, and how well (SPEC-008).

use std::collections::BTreeMap;

use thiserror::Error;

use crate::kinds::{EmptyKindId, KindId, KindRegistry, Look};

/// Why a diet is invalid, or inconsistent with its kinds.
#[derive(Debug, Clone, Error)]
pub enum DietError {
    /// Not TOML, or not the file's shape, such as an efficiency that is not a number.
    #[error("invalid file: {0}")]
    Toml(#[from] toml::de::Error),
    #[error(transparent)]
    EmptyKindId(#[from] EmptyKindId),
    #[error("{0} is not in the kind registry")]
    UnknownKind(KindId),
    #[error("{0} is not an item kind")]
    NotItem(KindId),
    #[error("the efficiency for {kind} must be a finite number of at least 0, but is {value}")]
    OutOfRange { kind: KindId, value: f64 },
}

/// A named diet, shared by the agent definitions that refer to it. Each entry maps an item
/// kind to an efficiency: the share of the item's nutrition the agent gains by eating it. A
/// kind the diet leaves out, or gives efficiency 0, is inedible.
#[derive(Debug, Clone, PartialEq)]
pub struct Diet {
    /// The diet's ID, which agent files name it by.
    pub id: String,
    pub efficiency: BTreeMap<KindId, f64>,
}

impl Diet {
    /// Load diet `id` from a TOML diet file and check it against `kinds`.
    pub fn from_toml(id: &str, source: &str, kinds: &KindRegistry) -> Result<Self, DietError> {
        let file: BTreeMap<String, f64> = toml::from_str(source)?;
        let diet = Self {
            id: id.to_owned(),
            efficiency: file
                .into_iter()
                .map(|(kind, value)| Ok((KindId::new(kind)?, value)))
                .collect::<Result<_, DietError>>()?,
        };
        diet.check(kinds)?;
        Ok(diet)
    }

    /// Check that every kind is an item kind in `kinds` and every efficiency is in range.
    pub fn check(&self, kinds: &KindRegistry) -> Result<(), DietError> {
        for (kind, &value) in &self.efficiency {
            match kinds.get(kind).map(|k| k.look) {
                None => return Err(DietError::UnknownKind(kind.clone())),
                Some(Look::Item(_)) => {}
                Some(_) => return Err(DietError::NotItem(kind.clone())),
            }
            if !(value.is_finite() && value >= 0.0) {
                return Err(DietError::OutOfRange {
                    kind: kind.clone(),
                    value,
                });
            }
        }
        Ok(())
    }

    /// The efficiency for `kind`: 0 when the diet does not list it.
    pub fn efficiency(&self, kind: &KindId) -> f64 {
        self.efficiency.get(kind).copied().unwrap_or(0.0)
    }
}
