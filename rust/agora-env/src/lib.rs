//! Data-only Agora environment and agent definitions.
//!
//! A [`KindRegistry`] declares every kind in a run once: terrain with its class and flags, and
//! items and creatures with their [`Appearance`]. It is the single source of truth for how
//! things look, read by the simulation and sent to viewers. [`builtin`] holds the kinds the
//! bundled environments use.
//!
//! An [`Environment`] is what a run is built from: its kinds, a [`Layout`] giving every cell's
//! terrain, and optionally an [`Ecology`] setting item properties and the rules that place
//! items. Layouts, ecologies, and environments load from separate TOML files, an environment
//! file naming its layout and ecology by ID, and [`bundled`] holds the files compiled into the
//! program. Behavior is specified by
//! SPEC-006 (`docs/components/simulation/specs/kinds-and-appearance.md`) and SPEC-007
//! (`docs/components/simulation/specs/environment-definitions.md`).
//!
//! An [`AgentDefinition`] lists the capabilities an agent is spawned with, such as a
//! [`Metabolism`] and a [`Diet`], and loads from a TOML agent file (SPEC-008,
//! `docs/components/simulation/specs/agent-definitions.md`). Diets are their own files, shared
//! by the agent files that name them. Agent definitions are separate from environments.
//!
//! This package holds no Bevy runtime types, so tools can use it without the simulation. The
//! `reflect` feature derives `bevy_reflect::Reflect` on the types simulation components hold.

mod agent;
pub mod builtin;
pub mod bundled;
mod definition;
mod diet;
mod ecology;
mod environment;
mod kinds;
mod layout;

pub use agent::{AgentDefinition, AgentDefinitionError, Metabolism};
pub use definition::DefinitionError;
pub use diet::{Diet, DietError};
pub use ecology::{Ecology, EcologyError, ItemProperties};
pub use environment::{Environment, EnvironmentError};
pub use kinds::{
    Appearance, EmptyKindId, Kind, KindId, KindRegistry, Look, RegistryError, Shape, Terrain,
    TerrainClass, Unit, UnitOutOfRange,
};
pub use layout::{Layout, LayoutError};
