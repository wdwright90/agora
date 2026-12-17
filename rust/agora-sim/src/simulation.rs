//! A single run's simulation world and its operations.

use std::collections::BTreeMap;
use std::sync::Arc;

use agora_env::{AgentDefinition, Environment, KindId, KindRegistry, Look};
use bevy_ecs::prelude::*;
use bevy_ecs::reflect::{AppTypeRegistry, ReflectComponent};
use bevy_ecs::system::RunSystemOnce;
use bevy_reflect::Reflect;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::error::{
    AdvanceError, AgentLimitError, RemoveError, SpawnError, StartError, SubmitError,
};
use crate::schedule::{self, Perceive, Stage};
use crate::types::{
    Advanced, AgentId, AgentView, GridPos, ItemView, MOVE_EFFORT, MOVEMENT_BUDGET, Move,
    Observation, Observations, Placement, Readiness, Removal, RemovalReason, StateId, Status,
    Submission, ViewState,
};

/// ChaCha stream reserved for future environment generation.
#[expect(dead_code, reason = "reserved so later streams keep their numbers")]
const GENERATION_STREAM: u64 = 0;
const SPAWN_STREAM: u64 = 1;
const SHUFFLE_STREAM: u64 = 2;
const ECOLOGY_STREAM: u64 = 3;

/// Configuration for creating a simulation.
#[derive(Debug, Clone, PartialEq)]
pub struct SimConfig {
    /// The run's kinds, terrain layout, and optional ecology (SPEC-007).
    pub environment: Environment,
    /// Run seed from which all of the run's random streams are derived.
    pub seed: u64,
}

// Every component derives `Reflect` and is registered in `Simulation::new`, so inspection can
// dump an entity's actual components (ADR-002).

/// Identifies an agent entity; read by future ECS systems that iterate agents.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Agent(AgentId);

#[derive(Component, Reflect)]
#[reflect(Component)]
struct Position(GridPos);

/// An entity's registered kind.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Kind(KindId);

/// An agent's energy, from 0 to 1. Only agents with a metabolism have it.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Energy(f64);

/// Effort an agent's actions have spent this step, cleared by the Metabolism stage. Every agent
/// records it; only an agent with a metabolism converts it to an energy cost.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Exertion(f64);

/// How an agent's energy falls: `decay` every step, and `rate` per unit of exertion.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Metabolism {
    decay: f64,
    rate: f64,
}

/// Marks an item entity, such as a berry. Items lie in cells without blocking movement, and a
/// cell holds at most one.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Item;

/// The efficiency of each item kind an agent can eat. Only agents with a diet have it, and
/// they also have a metabolism.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Diet(BTreeMap<KindId, f64>);

/// How many items of each kind an agent has eaten, for inspection rather than perception.
/// Agents with a diet have it.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct Eaten(BTreeMap<KindId, u64>);

/// The run's ecology: each item kind's nutrition, and how many of each kind the maintain rule
/// keeps on the map, in kind ID order. Empty for an environment without an ecology.
#[derive(Resource, Default)]
struct Ecology {
    nutrition: BTreeMap<KindId, f64>,
    maintain: Vec<(KindId, u32)>,
}

/// The run's kind registry and the kind given to spawned agents: the built-in agent kind
/// until spawning names a kind.
#[derive(Resource)]
struct Kinds {
    registry: Arc<KindRegistry>,
    agent: KindId,
}

/// Bounded grid dimensions, each cell's terrain, and a cell-to-agent index.
#[derive(Resource)]
struct Grid {
    width: u32,
    height: u32,
    /// Each cell's terrain kind, as an index into the kind registry, in row-major order
    /// (`y * width + x`). Only `Simulation::new` sets it; a future terrain change must update
    /// `blocked` with it.
    terrain: Vec<usize>,
    /// Whether each cell's terrain blocks movement, derived from `terrain`.
    blocked: Vec<bool>,
    /// Which agent, if any, occupies each cell, in row-major order (`y * width + x`).
    /// Answers "is this cell free?" in constant time during spawns and moves, and lists
    /// free cells in a fixed order for random spawning. It mirrors the agents' `Position`
    /// components and is updated alongside them on every spawn and move.
    occupancy: Vec<Option<AgentId>>,
    /// Which item entity, if any, lies in each cell, in row-major order. It mirrors the items'
    /// `Position` components; items do not move.
    items: Vec<Option<Entity>>,
}

impl Grid {
    fn index(&self, pos: GridPos) -> Option<usize> {
        (pos.x < self.width && pos.y < self.height)
            .then(|| pos.y as usize * self.width as usize + pos.x as usize)
    }

    /// Whether a cell can be entered: its terrain does not block movement and no agent is in it.
    fn is_free(&self, index: usize) -> bool {
        !self.blocked[index] && self.occupancy[index].is_none()
    }

    /// Whether an item can be placed in a cell: its terrain does not block movement and it
    /// holds no agent and no item.
    fn can_hold_item(&self, index: usize) -> bool {
        self.is_free(index) && self.items[index].is_none()
    }

    fn position(&self, index: usize) -> GridPos {
        let width = self.width as usize;
        GridPos::new((index % width) as u32, (index / width) as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Setup,
    Started,
}

#[derive(Resource)]
struct Lifecycle {
    phase: Phase,
    state: StateId,
    next_agent: u64,
}

/// Agent entities by ID. The ordered map gives a deterministic base order for shuffling.
#[derive(Resource, Default)]
struct Agents(BTreeMap<AgentId, Entity>);

/// Accepted actions for the current state.
#[derive(Resource, Default)]
struct PendingActions(BTreeMap<AgentId, Move>);

/// Agents whose energy reached 0 this step, found by the Metabolism stage and removed by the
/// Removal stage.
#[derive(Resource, Default)]
struct Starving(Vec<AgentId>);

/// Agents the current step removed, taken by `advance`.
#[derive(Resource, Default)]
struct Removed(Vec<Removal>);

/// Observations generated by the perception schedule, taken by the operation that ran it.
#[derive(Resource, Default)]
struct Perceived(Option<Observations>);

/// Per-run random streams, each derived from the run seed.
#[derive(Resource)]
struct RunRng {
    spawn: ChaCha8Rng,
    shuffle: ChaCha8Rng,
    /// Item placement by ecology rules.
    ecology: ChaCha8Rng,
}

fn stream(seed: u64, stream: u64) -> ChaCha8Rng {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    rng.set_stream(stream);
    rng
}

/// The simulation of one run: world state, action collection, and step execution.
///
/// Networking, authority, pacing, and deadlines belong to the server.
pub struct Simulation {
    world: World,
    /// Executes a step, stage by stage ([`Stage`]).
    step: Schedule,
    /// Generates observations for the current state.
    perceive: Schedule,
}

impl Simulation {
    /// Create a simulation in setup at state 0. The ecology's maintain rule places its items
    /// now, so they are present during setup (SPEC-001-R28).
    pub fn new(config: SimConfig) -> Self {
        let SimConfig { environment, seed } = config;
        let kinds = environment.kinds();
        let layout = environment.layout();
        // `Environment` guarantees every layout kind is registered terrain.
        let terrain: Vec<usize> = layout
            .cells()
            .iter()
            .map(|kind| kinds.index_of(kind).expect("layout kinds are registered"))
            .collect();
        let kinds_block: Vec<bool> = kinds
            .iter()
            .map(|kind| matches!(kind.look, Look::Terrain(t) if t.blocks_movement))
            .collect();
        let blocked = terrain.iter().map(|&index| kinds_block[index]).collect();
        let cells = terrain.len();

        let mut world = World::new();
        let types = AppTypeRegistry::default();
        {
            let mut types = types.write();
            types.register::<Agent>();
            types.register::<Position>();
            types.register::<Kind>();
            types.register::<Energy>();
            types.register::<Exertion>();
            types.register::<Metabolism>();
            types.register::<Item>();
            types.register::<Diet>();
            types.register::<Eaten>();
        }
        world.insert_resource(types);
        world.insert_resource(Grid {
            width: layout.width(),
            height: layout.height(),
            terrain,
            blocked,
            occupancy: vec![None; cells],
            items: vec![None; cells],
        });
        world.insert_resource(match environment.ecology() {
            Some(ecology) => Ecology {
                nutrition: ecology
                    .items
                    .iter()
                    .map(|(kind, properties)| (kind.clone(), properties.nutrition))
                    .collect(),
                maintain: ecology
                    .maintain
                    .iter()
                    .map(|(kind, &count)| (kind.clone(), count))
                    .collect(),
            },
            None => Ecology::default(),
        });
        world.insert_resource(Kinds {
            registry: Arc::clone(kinds),
            agent: agora_env::builtin::agent_kind(),
        });
        world.insert_resource(Lifecycle {
            phase: Phase::Setup,
            state: StateId(0),
            next_agent: 1,
        });
        world.insert_resource(Agents::default());
        world.insert_resource(PendingActions::default());
        world.insert_resource(Starving::default());
        world.insert_resource(Removed::default());
        world.insert_resource(Perceived::default());
        world.insert_resource(RunRng {
            spawn: stream(seed, SPAWN_STREAM),
            shuffle: stream(seed, SHUFFLE_STREAM),
            ecology: stream(seed, ECOLOGY_STREAM),
        });

        let mut step = schedule::step_schedule();
        step.add_systems((
            execute_actions.in_set(Stage::Actions),
            eat.in_set(Stage::Interactions),
            metabolize.in_set(Stage::Metabolism),
            remove_starving.in_set(Stage::Removal),
            maintain_items.in_set(Stage::Ecology),
            commit_step.in_set(Stage::Commit),
        ));
        let mut perceive = schedule::new_schedule(Perceive);
        perceive.add_systems(perceive_all);
        // Build both schedules now, so a conflicting pair of systems fails at creation.
        step.initialize(&mut world)
            .expect("the step schedule has no ambiguous systems");
        perceive
            .initialize(&mut world)
            .expect("the perception schedule has no ambiguous systems");
        world
            .run_system_once(maintain_items)
            .expect("the maintain rule runs");

        Self {
            world,
            step,
            perceive,
        }
    }

    /// Spawn an agent with the capabilities of `agent` during setup and return its assigned
    /// ID. `agent` must be checked ([`AgentDefinition::check`]); loaded definitions are.
    pub fn spawn(
        &mut self,
        placement: Placement,
        agent: &AgentDefinition,
    ) -> Result<AgentId, SpawnError> {
        debug_assert!(agent.check().is_ok(), "agent definitions are checked");
        if self.world.resource::<Lifecycle>().phase != Phase::Setup {
            return Err(SpawnError::NotInSetup);
        }

        let index = {
            let grid = self.world.resource::<Grid>();
            match placement {
                Placement::Cell(pos) => {
                    let index = grid.index(pos).ok_or(SpawnError::OutOfBounds(pos))?;
                    if grid.blocked[index] {
                        return Err(SpawnError::Blocked(pos));
                    }
                    if grid.occupancy[index].is_some() {
                        return Err(SpawnError::Occupied(pos));
                    }
                    index
                }
                Placement::Random => {
                    let free: Vec<usize> = (0..grid.occupancy.len())
                        .filter(|&i| grid.is_free(i))
                        .collect();
                    if free.is_empty() {
                        return Err(SpawnError::NoFreeCell);
                    }
                    let pick = self.random_index(free.len());
                    free[pick]
                }
            }
        };

        let id = {
            let mut lifecycle = self.world.resource_mut::<Lifecycle>();
            let id = AgentId(lifecycle.next_agent);
            lifecycle.next_agent += 1;
            id
        };
        let pos = {
            let mut grid = self.world.resource_mut::<Grid>();
            grid.occupancy[index] = Some(id);
            grid.position(index)
        };
        let kind = Kind(self.world.resource::<Kinds>().agent.clone());
        let mut entity = self
            .world
            .spawn((Agent(id), kind, Position(pos), Exertion(0.0)));
        if let Some(metabolism) = agent.metabolism {
            entity.insert((
                Energy(1.0),
                Metabolism {
                    decay: metabolism.decay,
                    rate: metabolism.rate,
                },
            ));
        }
        if let Some(diet) = &agent.diet {
            entity.insert((Diet(diet.efficiency.clone()), Eaten(BTreeMap::new())));
        }
        let entity = entity.id();
        self.world.resource_mut::<Agents>().0.insert(id, entity);
        Ok(id)
    }

    /// Close setup, open action collection, and return initial observations for state 0.
    ///
    /// The server enforces creator authority and the no-agents-and-no-viewers rejection.
    pub fn start(&mut self) -> Result<Observations, StartError> {
        let mut lifecycle = self.world.resource_mut::<Lifecycle>();
        if lifecycle.phase != Phase::Setup {
            return Err(StartError::AlreadyStarted);
        }
        lifecycle.phase = Phase::Started;
        Ok(self.observations())
    }

    /// Submit one agent's action for the current state.
    ///
    /// The first accepted submission for an agent and state is fixed.
    pub fn submit(&mut self, submission: Submission) -> Result<(), SubmitError> {
        let Submission {
            agent,
            target_state,
            action,
        } = submission;
        let lifecycle = self.world.resource::<Lifecycle>();
        if lifecycle.phase != Phase::Started {
            return Err(SubmitError::NotStarted);
        }
        let current = lifecycle.state;
        if !self.world.resource::<Agents>().0.contains_key(&agent) {
            return Err(SubmitError::UnknownAgent(agent));
        }
        if target_state != current {
            return Err(SubmitError::WrongTargetState {
                expected: current,
                supplied: target_state,
            });
        }
        if self
            .world
            .resource::<PendingActions>()
            .0
            .contains_key(&agent)
        {
            return Err(SubmitError::AlreadySubmitted(agent));
        }
        if action.distance > MOVEMENT_BUDGET {
            return Err(AgentLimitError::DistanceBudgetExceeded {
                distance: action.distance,
                budget: MOVEMENT_BUDGET,
            }
            .into());
        }
        self.world
            .resource_mut::<PendingActions>()
            .0
            .insert(agent, action);
        Ok(())
    }

    /// Report the run's phase/status and current state ID.
    pub fn readiness(&self) -> Readiness {
        let lifecycle = self.world.resource::<Lifecycle>();
        let agents = &self.world.resource::<Agents>().0;
        let status = match lifecycle.phase {
            Phase::Setup => Status::Setup,
            Phase::Started if agents.is_empty() => Status::StartedEmpty,
            Phase::Started => {
                let pending = &self.world.resource::<PendingActions>().0;
                Status::Collecting {
                    missing: agents
                        .keys()
                        .filter(|id| !pending.contains_key(id))
                        .copied()
                        .collect(),
                }
            }
        };
        Readiness {
            state: lifecycle.state,
            status,
        }
    }

    /// Execute one ready step and return the agents it removed and observations for the
    /// resulting state.
    ///
    /// Fails without changing the world or pending actions if the step is not ready.
    /// The server checks its pacing gate before calling this.
    pub fn advance(&mut self) -> Result<Advanced, AdvanceError> {
        match self.readiness().status {
            Status::Setup => return Err(AdvanceError::NotStarted),
            Status::StartedEmpty => return Err(AdvanceError::NoAgents),
            Status::Collecting { missing } if !missing.is_empty() => {
                return Err(AdvanceError::MissingActions { missing });
            }
            Status::Collecting { .. } => {}
        }

        self.step.run(&mut self.world);
        let removed = std::mem::take(&mut self.world.resource_mut::<Removed>().0);
        Ok(Advanced {
            removed,
            observations: self.observations(),
        })
    }

    /// Remove an agent immediately, in any phase, for server-driven cleanup such as session
    /// expiry. Frees its cell and discards any accepted action, without executing a step or
    /// changing the state ID. Its ID is not reused.
    ///
    /// Queued client-requested removal, which waits for the post-action boundary, is separate.
    pub fn remove(&mut self, agent: AgentId) -> Result<(), RemoveError> {
        let entity = self
            .world
            .resource_mut::<Agents>()
            .0
            .remove(&agent)
            .ok_or(RemoveError::UnknownAgent(agent))?;
        let pos = self.position(entity);
        let mut grid = self.world.resource_mut::<Grid>();
        let index = grid.index(pos).expect("agent position is in bounds");
        grid.occupancy[index] = None;
        self.world.despawn(entity);
        self.world.resource_mut::<PendingActions>().0.remove(&agent);
        Ok(())
    }

    /// Complete view of the current world for viewers.
    pub fn view(&self) -> ViewState {
        let grid = self.world.resource::<Grid>();
        let agents = self
            .world
            .resource::<Agents>()
            .0
            .iter()
            .map(|(&id, &entity)| AgentView {
                id,
                kind: self
                    .world
                    .get::<Kind>(entity)
                    .expect("agent entity has a kind")
                    .0
                    .clone(),
                position: self.position(entity),
            })
            .collect();
        let items = grid
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let kind = self.world.get::<Kind>((*item)?).expect("item has a kind");
                Some(ItemView {
                    kind: kind.0.clone(),
                    position: grid.position(index),
                })
            })
            .collect();
        ViewState {
            state: self.world.resource::<Lifecycle>().state,
            width: grid.width,
            height: grid.height,
            agents,
            items,
        }
    }

    /// The run's kind registry.
    pub fn kinds(&self) -> &Arc<KindRegistry> {
        &self.world.resource::<Kinds>().registry
    }

    /// Every cell's current terrain, as indices into [`kinds`](Self::kinds), in row-major order
    /// from the south-west corner (`y * width + x`).
    pub fn terrain(&self) -> &[usize] {
        &self.world.resource::<Grid>().terrain
    }

    /// Number of agents currently in the world.
    pub fn agent_count(&self) -> usize {
        self.world.resource::<Agents>().0.len()
    }

    /// Run the perception schedule and return its observations for the current state.
    fn observations(&mut self) -> Observations {
        self.perceive.run(&mut self.world);
        self.world
            .resource_mut::<Perceived>()
            .0
            .take()
            .expect("the perception schedule produces observations")
    }

    fn position(&self, entity: Entity) -> GridPos {
        self.world
            .get::<Position>(entity)
            .expect("agent entity has a position")
            .0
    }

    fn random_index(&mut self, len: usize) -> usize {
        use rand::RngExt;
        self.world
            .resource_mut::<RunRng>()
            .spawn
            .random_range(0..len)
    }
}

// Systems, each in one stage of the step (ADR-003) or in the perception schedule.

/// Actions stage: execute the accepted moves one at a time, in an order drawn from the shuffle
/// stream (SPEC-001-R12), each against the world as earlier moves left it (R13).
fn execute_actions(
    mut pending: ResMut<PendingActions>,
    agents: Res<Agents>,
    mut grid: ResMut<Grid>,
    mut rng: ResMut<RunRng>,
    mut movers: Query<(&mut Position, &mut Exertion)>,
) {
    use rand::seq::SliceRandom;

    let actions = std::mem::take(&mut pending.0);
    let mut order: Vec<AgentId> = actions.keys().copied().collect();
    order.shuffle(&mut rng.shuffle);
    for agent in order {
        let (mut position, mut exertion) = movers
            .get_mut(agents.0[&agent])
            .expect("agent entity has a position and exertion");
        let moved = execute_move(&mut grid, agent, &mut position.0, actions[&agent]);
        exertion.0 += MOVE_EFFORT * f64::from(moved);
    }
}

/// Execute one move against the current world and return the number of cells moved. Failed
/// moves leave the agent in place and move 0 cells.
fn execute_move(grid: &mut Grid, agent: AgentId, position: &mut GridPos, action: Move) -> u32 {
    if action.distance == 0 {
        return 0;
    }
    let from = *position;
    let Some(to) = from.neighbor(action.direction) else {
        return 0;
    };
    let Some(to_index) = grid.index(to) else {
        return 0;
    };
    if !grid.is_free(to_index) {
        return 0;
    }
    let from_index = grid.index(from).expect("agent position is in bounds");
    grid.occupancy[from_index] = None;
    grid.occupancy[to_index] = Some(agent);
    *position = to;
    1
}

/// Interactions stage: each agent with a diet eats the item in its cell if the diet gives the
/// item's kind an efficiency above 0, gaining nutrition times efficiency, capped at 1. The
/// item is removed and counted in the agent's record. Inedible items stay (SPEC-001-R29).
fn eat(
    mut grid: ResMut<Grid>,
    ecology: Res<Ecology>,
    mut eaters: Query<(&Position, &Diet, &mut Energy, &mut Eaten)>,
    items: Query<&Kind, With<Item>>,
    mut commands: Commands,
) {
    for (position, diet, mut energy, mut eaten) in &mut eaters {
        let index = grid.index(position.0).expect("agent position is in bounds");
        let Some(item) = grid.items[index] else {
            continue;
        };
        let kind = &items.get(item).expect("item has a kind").0;
        let efficiency = diet.0.get(kind).copied().unwrap_or(0.0);
        if efficiency <= 0.0 {
            continue;
        }
        let nutrition = ecology.nutrition.get(kind).copied().unwrap_or(0.0);
        energy.0 = (energy.0 + nutrition * efficiency).min(1.0);
        *eaten.0.entry(kind.clone()).or_default() += 1;
        grid.items[index] = None;
        commands.entity(item).despawn();
    }
}

/// An agent's metabolism and energy, present together or not at all.
type MetabolismMut<'a> = (&'a Metabolism, &'a mut Energy);

/// Metabolism stage: each agent with a metabolism loses its decay and its exertion's cost,
/// down to 0, and every agent's exertion is cleared. Agents at 0 are starving (SPEC-001-R24).
fn metabolize(
    mut agents: Query<(&Agent, &mut Exertion, Option<MetabolismMut>)>,
    mut starving: ResMut<Starving>,
) {
    for (agent, mut exertion, metabolism) in &mut agents {
        if let Some((metabolism, mut energy)) = metabolism {
            let cost = metabolism.decay + exertion.0 * metabolism.rate;
            energy.0 = (energy.0 - cost).max(0.0);
            if energy.0 == 0.0 {
                starving.0.push(agent.0);
            }
        }
        exertion.0 = 0.0;
    }
}

/// Removal stage: remove starving agents, freeing their cells, and record them in ascending
/// ID order for `advance` (SPEC-001-R25).
fn remove_starving(
    mut starving: ResMut<Starving>,
    mut removed: ResMut<Removed>,
    mut agents: ResMut<Agents>,
    mut grid: ResMut<Grid>,
    positions: Query<&Position>,
    mut commands: Commands,
) {
    let mut ids = std::mem::take(&mut starving.0);
    ids.sort_unstable();
    for agent in ids {
        let entity = agents.0.remove(&agent).expect("starving agents exist");
        let pos = positions
            .get(entity)
            .expect("agent entity has a position")
            .0;
        let index = grid.index(pos).expect("agent position is in bounds");
        grid.occupancy[index] = None;
        commands.entity(entity).despawn();
        removed.0.push(Removal {
            agent,
            reason: RemovalReason::Starved,
        });
    }
}

/// Ecology stage, and once at creation: for each kind in the maintain rule, in kind ID order,
/// place items until the map holds the rule's count. Each goes in a cell drawn uniformly from
/// the ecology stream among cells that can hold an item; when none is left, fewer are placed
/// (SPEC-001-R28).
fn maintain_items(
    mut grid: ResMut<Grid>,
    ecology: Res<Ecology>,
    mut rng: ResMut<RunRng>,
    items: Query<&Kind, With<Item>>,
    mut commands: Commands,
) {
    use rand::RngExt;

    // Count before placing: items spawned below exist only once the commands are applied.
    let mut present: BTreeMap<&KindId, usize> = BTreeMap::new();
    for &item in grid.items.iter().flatten() {
        *present
            .entry(&items.get(item).expect("item has a kind").0)
            .or_default() += 1;
    }
    for (kind, count) in &ecology.maintain {
        let present = present.get(kind).copied().unwrap_or(0);
        let mut free: Vec<usize> = (0..grid.items.len())
            .filter(|&i| grid.can_hold_item(i))
            .collect();
        for _ in present..*count as usize {
            if free.is_empty() {
                break;
            }
            let index = free.remove(rng.ecology.random_range(0..free.len()));
            let position = grid.position(index);
            let item = commands
                .spawn((Item, Kind(kind.clone()), Position(position)))
                .id();
            grid.items[index] = Some(item);
        }
    }
}

/// Commit stage: the state ID goes from N to N+1 (SPEC-001-R15).
fn commit_step(mut lifecycle: ResMut<Lifecycle>) {
    lifecycle.state.0 += 1;
}

/// Perception: every agent's observation, labeled with the current state. An agent with a
/// metabolism perceives its energy (SPEC-001-R26).
fn perceive_all(
    lifecycle: Res<Lifecycle>,
    agents: Res<Agents>,
    energies: Query<&Energy>,
    mut out: ResMut<Perceived>,
) {
    out.0 = Some(Observations {
        state: lifecycle.state,
        by_agent: agents
            .0
            .iter()
            .map(|(&id, &entity)| {
                let observation = Observation {
                    energy: energies.get(entity).ok().map(|energy| energy.0),
                };
                (id, observation)
            })
            .collect(),
    });
}

#[cfg(test)]
mod tests {
    use std::any::TypeId;

    use super::*;

    /// A simulation on a 3 x 3 floor whose ecology keeps `berries` berries of nutrition 0.25.
    fn berry_sim(berries: u32) -> Simulation {
        let berry = KindId::new(agora_env::builtin::BERRY).unwrap();
        let ecology = agora_env::Ecology {
            items: BTreeMap::from([(berry.clone(), agora_env::ItemProperties { nutrition: 0.25 })]),
            maintain: BTreeMap::from([(berry, berries)]),
        };
        let environment = agora_env::Environment::new(
            Arc::new(agora_env::builtin::registry()),
            Arc::new(
                agora_env::Layout::filled(3, 3, KindId::new(agora_env::builtin::FLOOR).unwrap())
                    .unwrap(),
            ),
        )
        .unwrap()
        .with_ecology(Arc::new(ecology))
        .unwrap();
        Simulation::new(SimConfig {
            environment,
            seed: 0,
        })
    }

    /// The bundled forager: a metabolism and a diet of berries.
    fn forager() -> AgentDefinition {
        agora_env::bundled::agents(&agora_env::builtin::registry()).unwrap()[0]
            .1
            .clone()
    }

    /// The type IDs of an entity's components, each checked to be registered for reflection.
    fn reflected_components(sim: &Simulation, entity: Entity) -> Vec<TypeId> {
        let types = sim.world.resource::<AppTypeRegistry>().read();
        let mut found: Vec<TypeId> = Vec::new();
        for info in sim.world.inspect_entity(entity).unwrap() {
            let type_id = info
                .type_id()
                .expect("simulation components are Rust types");
            assert!(
                types.get_type_data::<ReflectComponent>(type_id).is_some(),
                "a component is not registered for reflection: {type_id:?}"
            );
            found.push(type_id);
        }
        found
    }

    /// SPEC-001-R19: every component on an agent or item entity is registered for reflection.
    #[test]
    fn r19_agent_and_item_components_are_reflectable() {
        let mut sim = berry_sim(1);
        let agent = sim.spawn(Placement::Random, &forager()).unwrap();
        let entity = sim.world.resource::<Agents>().0[&agent];
        let found = reflected_components(&sim, entity);
        for expected in [
            TypeId::of::<Agent>(),
            TypeId::of::<Kind>(),
            TypeId::of::<Position>(),
            TypeId::of::<Energy>(),
            TypeId::of::<Exertion>(),
            TypeId::of::<Metabolism>(),
            TypeId::of::<Diet>(),
            TypeId::of::<Eaten>(),
        ] {
            assert!(found.contains(&expected));
        }

        let item = sim
            .world
            .resource::<Grid>()
            .items
            .iter()
            .flatten()
            .copied()
            .next();
        let found = reflected_components(&sim, item.expect("the berry was placed"));
        for expected in [
            TypeId::of::<Item>(),
            TypeId::of::<Kind>(),
            TypeId::of::<Position>(),
        ] {
            assert!(found.contains(&expected));
        }
    }

    /// SPEC-001-R22 and R23: an agent without a metabolism still records the effort of its
    /// moves, and the Metabolism stage clears it.
    #[test]
    fn r22_r23_an_agent_without_a_metabolism_records_effort() {
        let mut sim = berry_sim(0);
        let bare = AgentDefinition::default();
        let agent = sim
            .spawn(Placement::Cell(GridPos::new(1, 1)), &bare)
            .unwrap();
        let entity = sim.world.resource::<Agents>().0[&agent];
        sim.start().unwrap();
        sim.submit(Submission {
            agent,
            target_state: sim.readiness().state,
            action: Move::step(crate::Direction::North),
        })
        .unwrap();

        sim.world.run_system_once(execute_actions).unwrap();
        assert_eq!(sim.world.get::<Exertion>(entity).unwrap().0, MOVE_EFFORT);
        sim.world.run_system_once(metabolize).unwrap();
        assert_eq!(sim.world.get::<Exertion>(entity).unwrap().0, 0.0);
        assert!(sim.world.get::<Energy>(entity).is_none());
    }

    /// SPEC-001-R30: an agent with a diet records how many items of each kind it ate.
    #[test]
    fn r30_an_agent_records_what_it_ate() {
        // Every cell holds a berry, so the forager eats one each step.
        let mut sim = berry_sim(9);
        let agent = sim
            .spawn(Placement::Cell(GridPos::new(0, 0)), &forager())
            .unwrap();
        let entity = sim.world.resource::<Agents>().0[&agent];
        let berry = KindId::new(agora_env::builtin::BERRY).unwrap();
        assert!(sim.world.get::<Eaten>(entity).unwrap().0.is_empty());
        sim.start().unwrap();
        for (steps, direction) in [crate::Direction::North, crate::Direction::East]
            .into_iter()
            .enumerate()
        {
            sim.submit(Submission {
                agent,
                target_state: sim.readiness().state,
                action: Move::step(direction),
            })
            .unwrap();
            sim.advance().unwrap();
            let eaten = &sim.world.get::<Eaten>(entity).unwrap().0;
            assert_eq!(eaten, &BTreeMap::from([(berry.clone(), steps as u64 + 1)]));
        }
    }
}
