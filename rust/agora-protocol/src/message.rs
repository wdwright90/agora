//! Client and server messages. Each WebSocket text message carries one JSON object whose
//! `type` field selects the variant.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::error::{ErrorCode, ErrorResponse};
use crate::ids::{
    AgentDefinitionId, AgentId, CatalogEntryId, KindId, RequestId, RunId, SessionId, StateId,
};
use crate::kinds::{Kind, Unit};
use crate::pacing::{Pacing, PacingMode};
use crate::version::ProtocolVersion;

/// Messages sent by clients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// First message on every connection: the protocol version handshake. It belongs to the
    /// connection, does not create a session, and is not a request, so it has no request ID.
    Hello { protocol_version: ProtocolVersion },
    /// Create a run from a catalog entry and establish this connection's session as its creator.
    CreateRun {
        request_id: RequestId,
        catalog_entry: CatalogEntryId,
    },
    /// Join an existing run, establishing this connection's session.
    JoinRun {
        request_id: RequestId,
        run_id: RunId,
    },
    /// Spawn an agent owned by this session, with the capabilities of the agent catalog entry
    /// `agent`.
    Spawn {
        request_id: RequestId,
        placement: Placement,
        agent: AgentDefinitionId,
    },
    /// Close setup and start the run. Creator only.
    Start { request_id: RequestId },
    /// Submit actions for agents this session owns, all targeting `state_id`.
    Submit {
        request_id: RequestId,
        state_id: StateId,
        actions: Vec<ActionEntry>,
    },
    /// Become a viewer of the run until the connection closes.
    Watch { request_id: RequestId },
    /// Take pacing control while no other viewer holds it. Viewers only.
    ClaimPacing { request_id: RequestId },
    /// Change the pacing mode. Pacing controller only.
    SetPacing {
        request_id: RequestId,
        mode: PacingMode,
    },
    /// Allow one step while paused. Pacing controller only.
    StepOnce { request_id: RequestId },
    /// End this session: its agents are removed, and the connection may then create or join
    /// another run.
    LeaveRun { request_id: RequestId },
    /// Close the run for every session. Creator only.
    CloseRun { request_id: RequestId },
}

impl ClientMessage {
    /// The `type` wire name of every client message. A frame whose `type` is not listed here
    /// is an unknown message type rather than a malformed message.
    pub const TYPES: &[&str] = &[
        "hello",
        "create_run",
        "join_run",
        "spawn",
        "start",
        "submit",
        "watch",
        "claim_pacing",
        "set_pacing",
        "step_once",
        "leave_run",
        "close_run",
    ];

    /// The request ID, for every message except `hello`.
    pub fn request_id(&self) -> Option<RequestId> {
        match self {
            Self::Hello { .. } => None,
            Self::CreateRun { request_id, .. }
            | Self::JoinRun { request_id, .. }
            | Self::Spawn { request_id, .. }
            | Self::Start { request_id }
            | Self::Submit { request_id, .. }
            | Self::Watch { request_id }
            | Self::ClaimPacing { request_id }
            | Self::SetPacing { request_id, .. }
            | Self::StepOnce { request_id }
            | Self::LeaveRun { request_id }
            | Self::CloseRun { request_id } => Some(*request_id),
        }
    }
}

/// Messages sent by the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Successful handshake.
    Welcome { protocol_version: ProtocolVersion },
    /// Successful `create_run`.
    RunCreated {
        request_id: RequestId,
        run_id: RunId,
        session_id: SessionId,
        catalog_entry: CatalogEntryId,
        state_id: StateId,
        phase: RunPhase,
    },
    /// Successful `join_run`.
    RunJoined {
        request_id: RequestId,
        run_id: RunId,
        session_id: SessionId,
        catalog_entry: CatalogEntryId,
        state_id: StateId,
        phase: RunPhase,
    },
    /// Successful `spawn`: the agent has been placed.
    Spawned {
        request_id: RequestId,
        agent_id: AgentId,
    },
    /// Successful `start`: setup is closed and the run has started.
    Started { request_id: RequestId },
    /// Response to `submit`: one result per action entry, in the order submitted.
    Submitted {
        request_id: RequestId,
        state_id: StateId,
        results: Vec<EntryResult>,
    },
    /// Pushed by the server, not a response: this session's agents' observations of a state.
    Observations {
        state_id: StateId,
        observations: Vec<AgentObservation>,
    },
    /// Pushed by the server, not a response: the simulation removed one of this session's
    /// agents during a step. It precedes that step's observations.
    AgentRemoved {
        agent_id: AgentId,
        reason: RemovalReason,
    },
    /// Successful `watch`: the session is a viewer.
    Watching(Watching),
    /// Pushed by the server, not a response: the run's newest state, for viewers.
    ViewUpdate { view: View },
    /// Successful `claim_pacing`: this session holds pacing control.
    PacingClaimed { request_id: RequestId },
    /// Successful `set_pacing`: the new mode is in effect.
    PacingSet { request_id: RequestId },
    /// Successful `step_once`: one step may start once every agent is ready. The step's result
    /// arrives as a `view_update`.
    StepGranted { request_id: RequestId },
    /// Pushed by the server, not a response: the pacing mode or controller changed, for viewers.
    PacingUpdate { pacing: Pacing },
    /// Successful `leave_run`: the session has ended.
    Left { request_id: RequestId },
    /// Successful `close_run`: the run is closed and released.
    Closed { request_id: RequestId },
    /// Pushed by the server, not a response: the run was closed, and this session has ended.
    RunClosed { reason: CloseReason },
    /// Any failed request or rejected message.
    Error(ErrorResponse),
}

impl ServerMessage {
    /// The request ID of a response or an error. `None` for `welcome`, pushes, and errors
    /// without a usable request ID.
    pub fn request_id(&self) -> Option<RequestId> {
        match self {
            Self::RunCreated { request_id, .. }
            | Self::RunJoined { request_id, .. }
            | Self::Spawned { request_id, .. }
            | Self::Started { request_id }
            | Self::Submitted { request_id, .. }
            | Self::Watching(Watching { request_id, .. })
            | Self::PacingClaimed { request_id }
            | Self::PacingSet { request_id }
            | Self::StepGranted { request_id }
            | Self::Left { request_id }
            | Self::Closed { request_id } => Some(*request_id),
            Self::Error(error) => error.request_id,
            Self::Welcome { .. }
            | Self::Observations { .. }
            | Self::AgentRemoved { .. }
            | Self::ViewUpdate { .. }
            | Self::PacingUpdate { .. }
            | Self::RunClosed { .. } => None,
        }
    }
}

/// The response to `watch`. `view` and `pacing` are the run's current state, `kinds` is the
/// run's kind registry, which views refer to, and `terrain` is every cell's terrain when the
/// response was sent. Parsing checks that `terrain` fits the view and names terrain kinds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "WatchingFields")]
pub struct Watching {
    pub request_id: RequestId,
    pub view: View,
    pub pacing: Pacing,
    pub kinds: Vec<Kind>,
    /// Each cell's terrain as an index into `kinds`, in row-major order from the south-west
    /// corner: the cell at `(x, y)` is at `y * width + x`.
    pub terrain: Vec<u32>,
}

#[derive(Deserialize)]
struct WatchingFields {
    request_id: RequestId,
    view: View,
    pacing: Pacing,
    kinds: Vec<Kind>,
    terrain: Vec<u32>,
}

/// `terrain` in `watching` does not fit its view or kinds.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InvalidTerrain {
    #[error("terrain has {actual} cells, but the view is {width} x {height}")]
    WrongCellCount {
        width: u32,
        height: u32,
        actual: usize,
    },
    #[error("terrain index {0} is not a terrain kind in kinds")]
    NotTerrain(u32),
}

impl TryFrom<WatchingFields> for Watching {
    type Error = InvalidTerrain;

    fn try_from(fields: WatchingFields) -> Result<Self, Self::Error> {
        let WatchingFields {
            request_id,
            view,
            pacing,
            kinds,
            terrain,
        } = fields;
        let cells = u64::from(view.width) * u64::from(view.height);
        if terrain.len() as u64 != cells {
            return Err(InvalidTerrain::WrongCellCount {
                width: view.width,
                height: view.height,
                actual: terrain.len(),
            });
        }
        let mut checked = Vec::new();
        for &index in &terrain {
            if checked.contains(&index) {
                continue;
            }
            match kinds.get(index as usize) {
                Some(Kind::Terrain { .. }) => checked.push(index),
                _ => return Err(InvalidTerrain::NotTerrain(index)),
            }
        }
        Ok(Self {
            request_id,
            view,
            pacing,
            kinds,
            terrain,
        })
    }
}

/// Spawn placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Placement {
    /// A specific cell. `(0, 0)` is the south-west corner; `x` grows east and `y` grows north.
    Cell { x: u32, y: u32 },
    /// A cell chosen uniformly among unoccupied cells whose terrain does not block movement.
    Random,
}

/// One agent's action in a `submit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionEntry {
    pub agent_id: AgentId,
    pub action: Action,
}

/// An agent action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Move `distance` cells in `direction`. Distance 0 stays in place.
    Move { direction: Direction, distance: u32 },
}

/// Cardinal direction. North is `y + 1` and east is `x + 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    North,
    East,
    South,
    West,
}

/// The outcome of one action entry. The action was accepted when `error` is absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryResult {
    pub agent_id: AgentId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<EntryError>,
}

/// Why one action entry was rejected. The same fields as an error response, without the
/// request ID.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryError {
    pub code: ErrorCode,
    /// Human-readable description. Clients must not parse it.
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Map<String, serde_json::Value>>,
}

/// One agent's observation of a state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentObservation {
    pub agent_id: AgentId,
    pub observation: Observation,
}

/// An agent observation. Each sense is present only if the agent has it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    /// The agent's energy, from 0 to 1. Present when the agent has a metabolism.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy: Option<Unit>,
}

/// Why the simulation removed an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalReason {
    /// Its energy reached 0.
    Starved,
    /// A reason this version does not know.
    #[serde(other)]
    Other,
}

/// A complete view of a run's world, separate from agent observations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub state_id: StateId,
    pub phase: RunPhase,
    /// Grid width in cells.
    pub width: u32,
    /// Grid height in cells.
    pub height: u32,
    /// Every agent, in ascending ID order.
    pub agents: Vec<AgentView>,
    /// Every item, in row-major cell order from the south-west corner.
    pub items: Vec<ItemView>,
}

/// One agent's kind and position in a view. `(0, 0)` is the south-west corner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentView {
    pub agent_id: AgentId,
    /// The agent's kind, declared in the `kinds` sent with `watching`.
    pub kind: KindId,
    pub x: u32,
    pub y: u32,
}

/// One item's kind and position in a view. `(0, 0)` is the south-west corner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemView {
    /// The item's kind, declared in the `kinds` sent with `watching`.
    pub kind: KindId,
    pub x: u32,
    pub y: u32,
}

/// Why a run was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseReason {
    /// The creator sent `close_run`.
    ClosedByCreator,
    /// The creator's session expired while the run was still in setup, so it could never start.
    CreatorExpired,
    /// The creator left while the run was still in setup, so it could never start.
    CreatorLeft,
    /// A reason this version does not know.
    #[serde(other)]
    Other,
}

/// Run lifecycle phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPhase {
    Setup,
    Started,
}
