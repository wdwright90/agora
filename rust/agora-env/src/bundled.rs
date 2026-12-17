//! The layout, ecology, environment, diet, and agent files bundled with Agora, compiled into
//! the program (SPEC-007, SPEC-008).

use std::collections::BTreeMap;
use std::sync::Arc;

use thiserror::Error;

use crate::agent::{AgentDefinition, AgentDefinitionError};
use crate::definition::DefinitionError;
use crate::diet::{Diet, DietError};
use crate::ecology::{Ecology, EcologyError};
use crate::environment::Environment;
use crate::kinds::KindRegistry;
use crate::layout::Layout;

/// Each bundled layout's ID and TOML source. The files are in this package's
/// `environments/layouts` directory, named after their IDs, and use the
/// [built-in kinds](crate::builtin).
pub const LAYOUTS: &[(&str, &str)] = &[
    (
        "empty-grid-10x10",
        include_str!("../environments/layouts/empty-grid-10x10.toml"),
    ),
    (
        "divided-10x10",
        include_str!("../environments/layouts/divided-10x10.toml"),
    ),
];

/// Each bundled ecology's ID and TOML source. The files are in this package's
/// `environments/ecologies` directory, named after their IDs, and use the
/// [built-in kinds](crate::builtin).
pub const ECOLOGIES: &[(&str, &str)] = &[(
    "scattered-berries",
    include_str!("../environments/ecologies/scattered-berries.toml"),
)];

/// Each bundled environment's catalog entry ID and TOML source, in catalog order. The files
/// are in this package's `environments` directory, named after their IDs, and name layouts in
/// [`LAYOUTS`] and ecologies in [`ECOLOGIES`].
pub const ENVIRONMENTS: &[(&str, &str)] = &[
    (
        "empty-grid-10x10",
        include_str!("../environments/empty-grid-10x10.toml"),
    ),
    (
        "divided-10x10",
        include_str!("../environments/divided-10x10.toml"),
    ),
    (
        "forage-10x10",
        include_str!("../environments/forage-10x10.toml"),
    ),
];

/// Each bundled diet's ID and TOML source. The files are in this package's `diets` directory,
/// named after their IDs, and use the [built-in kinds](crate::builtin).
pub const DIETS: &[(&str, &str)] = &[("berries", include_str!("../diets/berries.toml"))];

/// Each bundled agent definition's catalog entry ID and TOML source, in catalog order. The
/// files are in this package's `agents` directory, named after their IDs, and name diets in
/// [`DIETS`].
pub const AGENTS: &[(&str, &str)] = &[("forager", include_str!("../agents/forager.toml"))];

/// Why the bundled files could not be loaded, naming the file that failed.
#[derive(Debug, Clone, Error)]
pub enum BundledError {
    #[error("bundled layout {id} is invalid: {error}")]
    Layout {
        id: &'static str,
        error: DefinitionError,
    },
    #[error("bundled ecology {id} is invalid: {error}")]
    Ecology {
        id: &'static str,
        error: EcologyError,
    },
    #[error("bundled environment {id} is invalid: {error}")]
    Environment {
        id: &'static str,
        error: DefinitionError,
    },
    #[error("bundled diet {id} is invalid: {error}")]
    Diet { id: &'static str, error: DietError },
    #[error("bundled agent {id} is invalid: {error}")]
    Agent {
        id: &'static str,
        error: AgentDefinitionError,
    },
}

/// Load every bundled environment with `kinds`, in catalog order.
///
/// Every bundled layout and then every bundled ecology is loaded first, including any that no
/// environment uses, and then each environment looks its layout and ecology up by ID.
pub fn environments(
    kinds: Arc<KindRegistry>,
) -> Result<Vec<(&'static str, Environment)>, BundledError> {
    let layouts = LAYOUTS
        .iter()
        .map(|&(id, source)| {
            Layout::from_toml(source, &kinds)
                .map(|layout| (id.to_owned(), Arc::new(layout)))
                .map_err(|error| BundledError::Layout { id, error })
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let ecologies = ECOLOGIES
        .iter()
        .map(|&(id, source)| {
            Ecology::from_toml(source, &kinds)
                .map(|ecology| (id.to_owned(), Arc::new(ecology)))
                .map_err(|error| BundledError::Ecology { id, error })
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    ENVIRONMENTS
        .iter()
        .map(|&(id, source)| {
            Environment::from_toml(source, Arc::clone(&kinds), &layouts, &ecologies)
                .map(|environment| (id, environment))
                .map_err(|error| BundledError::Environment { id, error })
        })
        .collect()
}

/// Load every bundled agent definition with `kinds`, in catalog order.
///
/// Every bundled diet is loaded first, including any that no agent uses, and then each agent
/// looks its diet up by ID.
pub fn agents(kinds: &KindRegistry) -> Result<Vec<(&'static str, AgentDefinition)>, BundledError> {
    let diets = DIETS
        .iter()
        .map(|&(id, source)| {
            Diet::from_toml(id, source, kinds)
                .map(|diet| (id.to_owned(), Arc::new(diet)))
                .map_err(|error| BundledError::Diet { id, error })
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    AGENTS
        .iter()
        .map(|&(id, source)| {
            AgentDefinition::from_toml(source, &diets)
                .map(|definition| (id, definition))
                .map_err(|error| BundledError::Agent { id, error })
        })
        .collect()
}
