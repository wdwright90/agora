//! Rust types for the Agora client protocol.
//!
//! The canonical definition is SPEC-002 (`docs/contracts/client-protocol.md`); these types
//! implement it and are checked against its shared JSON fixtures. This crate has no networking.

mod error;
mod ids;
mod kinds;
mod message;
mod pacing;
mod version;

pub use error::{ErrorCode, ErrorResponse};
pub use ids::{
    AgentDefinitionId, AgentId, CatalogEntryId, EmptyId, KindId, MAX_SAFE_INTEGER, OutOfRange,
    RequestId, RunId, SessionId, StateId,
};
pub use kinds::{Appearance, Kind, Shape, TerrainClass, Unit, UnitOutOfRange};
pub use message::{
    Action, ActionEntry, AgentObservation, AgentView, ClientMessage, CloseReason, Direction,
    EntryError, EntryResult, InvalidTerrain, ItemView, Observation, Placement, RemovalReason,
    RunPhase, ServerMessage, View, Watching,
};
pub use pacing::{IntervalMs, Pacing, PacingMode};
pub use version::{InvalidVersion, PROTOCOL_VERSION, ProtocolVersion};
