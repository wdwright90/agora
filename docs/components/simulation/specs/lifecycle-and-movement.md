---
id: SPEC-001
status: draft
owner: maintainer
parents: [CDD-001]
packages: [agora-sim]
---

# Simulation lifecycle and movement

## Purpose and scope

This spec defines the observable behavior of the [simulation component](../cdd.md) that is currently implemented. It covers:

- creating a bounded grid from an environment ([SPEC-007](environment-definitions.md)), with each cell's terrain
- spawning agents during setup, each with the capabilities of an agent definition ([SPEC-008](agent-definitions.md))
- Start
- action submission
- readiness
- advancing a step with MVP move actions
- viewer state
- immediate agent removal, used for session-expiry cleanup
- agent kinds, from the run's kind registry ([SPEC-006](kinds-and-appearance.md))
- terrain that blocks movement
- metabolism: energy, the effort moves spend, decay, starvation and the removal of starved agents, and agents perceiving their energy
- items placed and kept on the map by the environment's ecology, and agents eating them by their diets
- reflection of simulation components, for inspection

It is extended feature by feature. Each change updates these requirements together with the implementation and its tests.

The CDD and [SADD](../../../architecture/sadd.md) define further behavior that is not yet covered here and is not implemented:

- spawning agents after Start, and client-requested removal, including queued membership changes and admission into a started empty run
- batch submission
- observation suppression and restoration
- clearing a pending action on reconnection
- live edits, including changing terrain
- sight, which will use terrain's `blocks_sight` flag
- agents seeing items, which comes with sight (AGORA-005 chunk 5); until then an agent notices food only by its energy rising
- ecology rules other than keeping a number of items on the map, such as respawn delays
- an explicit eat action

Server responsibilities are out of scope: connections, authority, pacing, deadlines, request correlation, and wire formats. Wire representations belong to shared contracts.

## Terminology and preconditions

- **State N:** the world-state identifier. A new simulation starts at state 0. Only a real step increments it.
- **Setup:** the phase before Start. **Started:** the phase after Start. Collection and started-empty are statuses of a started run.
- **Metabolism**, **energy**, and **effort:** every agent's actions spend effort. An agent with a metabolism ([SPEC-008-R02](agent-definitions.md#capability-reference)) also has energy from 0 to 1, and the step converts its effort to an energy cost.
- **Item:** a thing of an item kind ([SPEC-006](kinds-and-appearance.md)) lying in a cell, such as a berry. Items do not move.
- **Ecology:** the environment's item properties, such as nutrition, and its rules, such as the **maintain rule**, which keeps a number of items of each kind on the map ([SPEC-007-R08](environment-definitions.md#ecology-files)). An environment without an ecology has no items.
- **Diet** and **efficiency:** the item kinds an agent can eat, each with the share of its nutrition the agent gains ([SPEC-008-R06](agent-definitions.md#diets)). An item kind is **edible** to an agent whose diet gives it an efficiency above 0.
- **Operations are synchronous.** Each call completes before the next is processed, so callers never observe the execution phase. The server serializes calls into one simulation.

## Requirements

### Creation and coordinates

- **SPEC-001-R01:** Creating a simulation takes an environment ([SPEC-007](environment-definitions.md)) and a run seed. It cannot fail, because an environment is already checked ([SPEC-007-R02](environment-definitions.md#layouts-and-environments)). The grid has the layout's width and height, and each cell has the layout's terrain kind. The kind registry is the environment's ([SPEC-006](kinds-and-appearance.md)), and every spawned agent has the built-in `agent` kind ([SPEC-006-R04](kinds-and-appearance.md#built-in-kinds)), which the environment's registry declares. The new simulation is in setup at state 0 with no agents, and with the items its ecology's maintain rule places (R28).
- **SPEC-001-R02:** Cells use unsigned `(x, y)` coordinates. `(0, 0)` is the south-west corner; `x` grows east and `y` grows north. North is `y + 1`, east is `x + 1`, south is `y − 1`, and west is `x − 1`. A cell is in bounds when `x < width` and `y < height`.

### Spawning

- **SPEC-001-R03:** Spawning takes a placement and an agent definition ([SPEC-008](agent-definitions.md)), and the agent has exactly the definition's capabilities (R22). During setup, spawning at an explicit cell succeeds when the cell is in bounds, its terrain does not block movement, and it is unoccupied, and returns the new agent's ID. The checks run in that order: a cell outside the grid returns an out-of-bounds error, a cell whose terrain blocks movement returns a blocked error, and an occupied cell returns an occupied error. No error changes the world. Spawning does not change the state ID.
- **SPEC-001-R04:** A random spawn chooses uniformly among all cells whose terrain does not block movement and that are unoccupied when the spawn is applied. It draws from the run's spawn stream. If no cell is free, it returns a no-free-cell error and changes nothing.
- **SPEC-001-R05:** Agent IDs are unsigned 64-bit integers, assigned sequentially from 1 in successful spawn order and unique within the run. Failed spawns do not consume an ID.
- **SPEC-001-R06:** *(Interim.)* Spawning after Start returns a not-in-setup error. Post-Start admission, as described in the CDD, will replace this rule.

### Start

- **SPEC-001-R07:** Start succeeds only in setup, and only once. It opens collection targeting state 0 without executing a step or changing the state ID. It returns an observation for every agent (R26), keyed by agent ID and labeled state 0. A second Start returns an already-started error. The simulation allows Start with zero agents. Rejecting a run with neither agents nor connected viewers is the server's job, and the simulation exposes its agent count for that check.

### Submission

- **SPEC-001-R08:** A submission contains an agent ID, a target state ID, and a move. The checks run in this order, and the first failure returns its error:
  1. The run must be started (*not-started*).
  2. The agent must exist (*unknown-agent*).
  3. The target must equal the current state (*wrong-target-state*, reporting the expected and supplied values).
  4. The agent must not already have an accepted action for this state (*already-submitted*).
  5. The action must be within the agent's limits. A distance above the movement budget of 1 is rejected with *distance-budget-exceeded*.

  Checks 1–4 are *submission errors*: the submission is malformed or doesn't fit the run's current state. Check 5 is an *agent-limit error*: a well-formed action that exceeds what this agent can do. The two categories are kept distinct so that limit checks can grow with agent properties. A rejected submission does not fill the agent's action slot.
- **SPEC-001-R09:** The first accepted submission for an agent in a state is fixed. Later submissions for that agent and state are rejected, and the accepted action is kept.

### Readiness

- **SPEC-001-R10:** A readiness query returns the current state ID and one of three statuses:
  - *setup*
  - *started-empty* (started with no agents)
  - *collecting*, which lists the agents still missing an accepted action in ascending ID order

  The run is ready to advance only when it is collecting and that list is empty.

### Advancement

- **SPEC-001-R11:** Advancing a run that isn't ready returns an error: not-started in setup, no-agents when started-empty, or missing-actions (listing the agents) while collecting. The error leaves the world, the state ID, and the accepted actions unchanged.
- **SPEC-001-R12:** Each step executes the accepted actions one at a time, in an order drawn from the run's shuffle stream. The shuffle is a uniform random permutation of the agents in ascending ID order. The order in which submissions arrived does not affect it.
- **SPEC-001-R13:** Each move runs against the world as earlier moves in the same step have left it:
  - Distance 0 stays in place and ignores direction.
  - Distance 1 moves to the adjacent cell in the given direction. It fails if that cell is out of bounds, has terrain that blocks movement, or is occupied at that point in the step.
  - A failed move leaves the agent in place and uses up its action.
  - An agent can enter a cell that another agent vacated earlier in the same step.
  - No per-action outcome is returned.
- **SPEC-001-R14:** At most one agent occupies any cell at all times.
- **SPEC-001-R15:** After all moves execute, the state ID goes from N to N+1 and the accepted actions are cleared. Advancing returns the agents the step removed (R25) and an observation for every remaining agent (R26), keyed by agent ID and labeled N+1. Collection then targets N+1.
- **SPEC-001-R21:** A step runs in the stages of CDD-001's [stage table](../cdd.md#step-stages), in that order, and each stage finishes before the next begins: moves run in the Actions stage, agents eat in the Interactions stage, energy is accounted in the Metabolism stage, starved agents are removed in the Removal stage, items are kept up in the Ecology stage, the state ID changes in the Commit stage, and observations are generated in Perception, which also produces Start's observations. Building the simulation fails if two of its systems have conflicting access to the same data without a declared order. A step runs on a single thread.

### Metabolism

- **SPEC-001-R22:** An agent spawned with a metabolism starts with energy 1. An agent without one has no energy and never starves, but still records the effort its actions spend.
- **SPEC-001-R23:** In the Actions stage, a move by any agent adds 0.005 effort for each cell it moves. A move that fails, and a move of distance 0, add none. Each action owns its cost, so the Metabolism stage does not need to know which actions exist.
- **SPEC-001-R24:** In the Metabolism stage, each agent with a metabolism loses its `decay` plus its effort for the step times its `rate`, as one cost, and its energy stops at 0 rather than going below. Every agent's effort is then cleared. An agent whose energy is 0 is starving.
- **SPEC-001-R25:** In the Removal stage, starving agents are removed: each frees its cell and leaves the run, as in R18, and its ID is not reused. The step's result lists the agents it removed, in ascending ID order, each with the reason *starved*. A removed agent has no observation of the new state, and a started run whose last agent starves is started-empty. Removal happens after every action of the step, so an agent that starves still made its move, and its cell is free from the next step.
- **SPEC-001-R26:** An observation holds what the agent perceives. An agent with a metabolism perceives its energy at full precision, after the step's Metabolism stage; an agent without one has no energy in its observation, so a bare agent's observation is empty.

### Items and eating

- **SPEC-001-R27:** An item lies in one cell, and a cell holds at most one item. Items do not block spawning or movement, so an agent can spawn or move onto a cell with an item, and an agent that does not eat it leaves it there.
- **SPEC-001-R28:** The maintain rule runs once when the simulation is created and then in the Ecology stage of every step, after the Removal stage. For each kind it names, in kind ID order, it places items of that kind until the map holds the rule's count of them. Each item goes in a cell drawn uniformly from the run's ecology stream (R17) among the cells that can hold one: in bounds, with terrain that does not block movement, and holding no agent and no item. When no such cell is left, fewer items are placed. So an item eaten in a step is replaced in the same step, never in the eater's cell, and a cell freed by a removal can receive one.
- **SPEC-001-R29:** In the Interactions stage, after the Actions stage, each agent with a diet whose cell holds an item of a kind that is edible to it eats the item, whether it moved there or stayed: its energy rises by the item's nutrition from the ecology times the diet's efficiency, capped at 1, and the item is removed. Eating comes before the Metabolism stage, so a step's decay and effort cost apply after the gain. An agent without a diet, or whose diet gives the kind efficiency 0, does not eat it, and the item stays. Setup and Start do not eat.
- **SPEC-001-R30:** An agent with a diet records how many items of each kind it has eaten, for inspection (R19). It is not part of the agent's observation.

### Viewer state

- **SPEC-001-R16:** In any phase, the viewer state returns the current state ID, the grid dimensions, every agent's ID, kind, and position in ascending ID order, and every item's kind and position in row-major cell order from the south-west corner (`y * width + x`). It is separate from agent observations. The simulation also exposes its kind registry.

### Terrain

- **SPEC-001-R20:** The simulation exposes every cell's current terrain as an index into its kind registry, in the cell order of [SPEC-007-R01](environment-definitions.md#layouts-and-environments): row-major from the south-west corner, at `y * width + x`. Terrain comes from the environment and does not change during a run yet. Terrain whose kind blocks movement stops spawns (R03, R04) and moves (R13) as the grid's edge does. The `blocks_sight` flag has no effect yet.

### Removal

- **SPEC-001-R18:** Removing an agent takes effect immediately, in any phase. It frees the agent's cell and discards any accepted action for it. It executes no step, leaves the state ID unchanged, and produces no observation. Removed agents' IDs are not reused. Removing an agent that does not exist returns an unknown-agent error. After removal, readiness no longer waits for the agent, and a started run whose last agent is removed is started-empty. This is the server-driven session-expiry cleanup: the server removes an expired session's agents promptly, as the SADD's [session-expiry rule](../../../architecture/sadd.md#simulation-step-coordination) requires. Operations are synchronous, so no step is ever executing when it is called. Client-requested removal, which waits for the post-action boundary, is a separate operation that is not built yet.

### Inspection

- **SPEC-001-R19:** Every component on a simulation entity derives Bevy's `Reflect` and is registered in the simulation world's type registry, so inspection can dump an entity's actual components ([ADR-002](../../../decisions/0002-inspection-and-debug-visualization.md)). The debug channel that uses this is not built yet.

### Reproducibility

- **SPEC-001-R17:** Within the same build and platform, two simulations with the same configuration, including the seed, that receive the same ordered sequence of operations produce identical results and viewer states. Each run has its own random streams, derived from its seed with ChaCha8: stream 0 is reserved for environment generation, stream 1 is for spawning, stream 2 is for shuffling execution order, and stream 3 is for placing items by ecology rules. Drawing from one stream does not affect another.

## Interfaces and data

The Rust API is `agora_sim::Simulation`, created from a `SimConfig` holding an `agora_env::Environment` and a seed. Operation names map to `new`, `spawn`, `start`, `submit`, `readiness`, `advance`, `view`, `remove`, `kinds`, `terrain`, and `agent_count`. `spawn` takes an `agora_env::AgentDefinition`, `view` returns a `ViewState` whose `items` are `ItemView`s, `advance` returns an `Advanced` with the step's `Removal`s and its `Observations`, and an `Observation`'s `energy` is present for an agent with a metabolism. `MOVE_EFFORT` is the effort per cell moved. Error variants correspond to the error names above. These are internal package interfaces, not wire contracts.

## Acceptance criteria and verification

Tests are in `rust/agora-sim/tests/lifecycle_and_movement.rs`, except R19's, which inspects the world from a unit test in `rust/agora-sim/src/simulation.rs`, and R21's, which are unit tests in `rust/agora-sim/src/schedule.rs`. Each test name starts with the requirement ID it checks.

| Requirement | Check and expected outcome | Test |
| --- | --- | --- |
| R01, R20 | New simulation is in setup at state 0 with no agents; the grid's size and terrain come from the layout, in the documented order; agents get the built-in `agent` kind. | `r01_*` |
| R02 | Each direction moves along the documented axis. | `r02_*` |
| R03 | Explicit spawn succeeds; out-of-bounds, blocked, and occupied cells fail without changes. | `r03_*` |
| R04 | Random spawns fill every free cell and then report no free cell; picks cover the free cells; cells with blocking terrain are never picked. | `r04_*` |
| R05 | IDs are 1, 2, … and failed spawns don't consume an ID. | `r05_*` |
| R06 | Spawning after Start fails. | `r06_*` |
| R07 | Start returns state-0 observations for all agents, works with zero agents, and can't be repeated. | `r07_*` |
| R22 | An agent with a metabolism observes energy 1 at Start, and a bare agent an empty observation; a bare agent moving for 300 steps never starves; a bare agent's move records its effort and the Metabolism stage clears it. | `r22_*`, `r22_r23_*` (unit test) |
| R23 | Staying, a move into a wall, off the grid, or into another agent spends nothing; a successful move costs its effort times the rate. | `r23_*` |
| R24 | Energy falls by decay plus effort times rate, and effort is cleared after each step; energy stops at 0, including when the cost is larger than what is left; the bundled forager starves after 200 or 201 idle steps and 100 or 101 moving steps. | `r24_*` |
| R25 | A starving agent is reported as starved and removed, without an observation, leaving the run started-empty when it was the last; several are reported in ID order and their cells can be entered next step; a removed agent cannot submit or be removed again. | `r24_r25_*`, `r25_*` |
| R26 | Energy is observed at full precision. | `r26_*` |
| R27 | An environment without an ecology has no items; agents spawn and move onto items, and a bare agent leaves them. | `r27_*` |
| R28 | Items are placed at creation on distinct floor cells, never on walls; fewer are placed when cells run out; an eaten item is replaced the same step away from the eater; placement repeats with a seed, differs across seeds, and does not change random spawns. | `r16_r28_*`, `r28_*`, `r28_r29_*` |
| R29 | An agent eats edible food it moves onto or stays on, gaining nutrition times efficiency capped at 1 before decay; agents without a diet, with an empty diet, or with efficiency 0 leave the item; the bundled forager eats the bundled berries. | `r29_*`, `r28_r29_*` |
| R30 | A forager's record counts each berry it eats. | `r30_*` (unit test) |
| R08 | Each rejection returns its error, and a rejected submission leaves the slot open. | `r08_*` |
| R09 | A second submission for the same agent and state is rejected; the first action executes. | `r09_*` |
| R10 | Each status is reported, and missing agents shrink as actions are accepted. | `r10_*` |
| R11 | Advancing before the run is ready fails without changes. | `r11_*` |
| R12, R13, R14 | Blocked moves, edges, and blocking terrain fail. Contested cells and follow-the-leader moves produce both possible outcomes depending on shuffle order, and cells are never shared. | `r12_*`, `r13_*`, `r14_*` |
| R15 | The state ID increments, observations carry N+1, and actions clear. | `r15_*` |
| R16 | View contents, including each agent's kind, in setup and after steps, and items in row-major order. | `r16_*`, `r16_r28_*` |
| R17 | Identical seeds and inputs give identical histories; different seeds can differ. | `r17_*` |
| R19 | Every component on an agent entity, including energy, effort, metabolism, diet, and the eaten record, and on an item entity, is registered for reflection. | `r19_*` (unit test) |
| R21 | The stage order in code matches the CDD's table; the step schedule runs stages in that order, and the order holds across stages with no systems; unordered conflicting systems fail the build and ordering them fixes it. Moves, eating, metabolism, removal, item upkeep, the state change, and observations are covered by R12 to R15 and R22 to R29. | `r21_*` (unit tests) |
| R18 | Removal frees the cell without changing the state or reusing the ID; unknown agents fail; a removed agent's action is discarded; removing the only missing agent makes the run ready; removing every agent leaves it started-empty. | `r18_*` |

## Open questions

- Post-Start spawning, client-requested removal, suppression, reconnection reset, and batch submission. See the CDD's open questions. The server submits batch entries one at a time, as the CDD permits.
- Sharing types with `agora-protocol` is deferred. For the MVP the simulation keeps its own types, and the server maps them.
