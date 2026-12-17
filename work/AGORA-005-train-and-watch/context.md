# Context: decisions from M2 planning

The maintainer agreed these decisions on 2026-09-27, while planning the milestone. System-level rules are also in the [SADD](../../docs/architecture/sadd.md) and simulation design in [CDD-001](../../docs/components/simulation/cdd.md); this record keeps the reasoning and the details that will become spec requirements with their features. The old proof-of-concept (`agora-poc`) was used as evidence only: its `forage-v1` environment, with sight, satiation, and respawning food, trained with PPO to about 7.6 times shorter episodes.

## Scope

- Single-agent learning first; several agents are M3.
- Foraging with sight, hunger, and food, plus walls to make environments differ: an open field, a sparse field, and rooms.
- The long-term aim is a deep, immersive simulation, with feelings such as exertion, lack of sleep, and hunger kept distinct. M2 takes the first step only.

## Metabolism and food

- An agent's **metabolism** is a capability set at spawn, with defaults from the environment (revised on 2026-09-30: a built-in default, not the environment's; see [chunk 4 decisions](#chunk-4-decisions)). It holds an energy level from 0 to 1, a per-step decay, an extra cost for moving, and a **diet**.
- A **diet** maps food kinds to an efficiency: 0 means the agent cannot eat that kind, and a negative value could later mean poison. It can grow into several nutrients digested differently.
- **Food items** have a kind and a nutrition value, lie in cells, and do not block movement. A cell holds at most one item.
- **Eating is automatic** for now: an agent that ends its move on an item it can eat consumes it and gains nutrition × efficiency, capped at full. Items it cannot eat stay. An explicit `eat` action may come later.
- At energy 0 the agent **starves** and is removed, which ends its episode.
- The simulation keeps a per-agent record of what it ate, for inspection and recordings; it is not part of perception.
- Agents without a metabolism are unaffected by food, which is harmless scenery to them.

## Perception

- CDD-001's principle is refined: do not expose hidden simulation state, but translate directly where the simulated quantity and the agent's perception naturally match.
- The agent perceives its **energy at full precision**, so it can learn that moving costs more than waiting. A separate exertion or fatigue signal is later work (M4).
- Whether an agent perceives that it has just eaten, beyond its energy rising, is left open until diets make it matter.

## Appearance

- A **registry** declares every kind (terrain, items, and creatures) once, with its appearance. It is the single source of truth for sight, the viewer's drawing, and future camera sight, following ADR-002's ownership rule.
- **Hue** and **size** are numbers from 0 to 1, so new kinds are easy to add and mimics can be close but slightly off. **Shape** is a class. Once there are several agent types, they are told apart by classes.
- **Terrain** has a class (floor or wall, and more later) plus flags where relevant: whether it blocks movement and whether it blocks sight.
- Agents get a default appearance, and species later get their own, so agents stay visually distinct.
- Brightness, patterns, and other features wait until an environment needs them.

## Sight

- A **square window** centred on the agent with north up, as a stepping stone to a **facing cone** in M4.
- **Range** is a stat on the agent's sight capability (radius, for example 5 for 11 × 11 cells). More stats come later.
- **Line of sight** from the start: walls block sight, so walls do not feel broken.
- Each visible cell has three **slots**: terrain (exactly one), item (at most one), and creature (at most one). The agent sees itself in the centre cell. A hidden cell is **unseen**, which hides everything about it. Memory is the client's job.
- Cells beyond the grid's edge are treated as **walls**, so the edge looks and behaves like a wall and anything past it is unseen. Environments with wrapping edges would differ; that is a later, per-environment rule.

### On the wire

The observation carries a structured grid, readable and language-neutral, in a fixed cell order declared by the sight capability (rows north to south, each west to east, agent at the centre). A sketch, to be specified with its feature:

```json
{
  "sight": {
    "radius": 5,
    "cells": [
      { "terrain": "wall" },
      "unseen",
      { "terrain": "floor", "item": { "hue": 0.02, "shape": "round", "size": 0.3 } },
      { "terrain": "floor", "creature": { "hue": 0.6, "shape": "agent", "size": 0.5 } }
    ]
  },
  "energy": 0.73
}
```

Missing slots mean nothing is there, and numbers are sent at full precision.

### The flattener

Both client libraries provide a generic flattener, driven by the capability definitions and checked against shared fixtures so Rust and Python produce identical arrays. It returns **named arrays per sense** (for example `sight` as layers × 11 × 11, and `energy` as one value), with an optional helper that flattens everything into one vector. Sight layers:

| Part | Encoding |
| --- | --- |
| unseen | one layer, 1 where unseen; other layers are 0 there |
| terrain class | one layer per class |
| terrain flags | one layer each for blocks movement and blocks sight |
| item or creature present | one layer each |
| hue | two layers per slot: the cosine and sine of the hue angle, because hue wraps around |
| size | one layer per slot |
| shape class | one layer per class, per slot |

Adding a shape or terrain class adds layers, which is a capability version change; a new kind using existing classes changes nothing.

### Recorded for later

- **Polar rays** (fixed angles, reporting the nearest hit and its distance, as in Unity ML-Agents): compact and range-independent, and a natural fit for a facing cone, but they miss what lies behind the first hit or between rays, and do not carry terrain area. Revisit with facing in M4, most likely first as a flattener option, since the structured grid already carries what rays need.
- **Camera sight**: rendering the agent's view as an image from the shared appearance registry, first as CPU sprite compositing in 2D and eventually from a 3D world. It gives real visual learning but costs far more training and rendering, and needs a binary transport encoding. Kept as a far-future sense, separate from the simulation core per ADR-001. A rasterized image of the grid features is a cheaper middle step.
- A compact binary encoding for observations, if their size ever matters.

## Environments and ecology

- (Refined on 2026-09-30 into separate layout and ecology files; see [chunk 4 decisions](#chunk-4-decisions).) An environment is a **layout** (the grid and its walls) plus **ecology rules** (for example, keep 12 berries on the map, respawning at random free cells). A catalog entry names a combination, so the same layout can appear with and without food. Composing rule sets freely is M7.
- The **simulation manages** ecology through rules: Rust systems configured by the environment definition, using the run's seeded random streams. New kinds of rule need Rust code; configuring existing rules is data.
- A privileged **director and editing API** (for curricula, experiments, and viewer editing) is the long-term plan, in M7.
- Environment definitions move into their own data-only package, as discussed on PR #5: its trigger, a real definition format, is met by this milestone.

## Episodes and run lifecycle

- **A new run per episode**, for isolation and simple lifecycle rules.
- **`leave_run`**: a session ends at once, its agents are removed, and a run with no sessions left is released immediately, so finished runs do not linger.
- **`close_run`**: the creator closes the run for everyone. The others receive a `run_closed {reason}` push, and the run is released. The same push covers a setup run whose creator expires.
- **`agent_removed {agent_id, reason}`** tells a client its agent was removed, for example because it starved.
- A connection may hold **several sessions in sequence** (at most one at a time), so a trainer can reuse one connection across episodes.
- The step limit that truncates an episode belongs to the trainer.

## Python

- The Python client and trainer live in **`python/` in this repository**, for easy access and as a ready-made trainer for people who do not want to customize. Custom clients can still be separate projects built on the shared contracts.
- An `asyncio` + `websockets` client library, a **Gymnasium** environment wrapper, and **Stable-Baselines3 PPO** (PyTorch, with its multi-input policy for named arrays), packaged with **uv**. A custom trainer only if SB3 falls short.
- Training runs several environments in parallel as separate runs. Watching a training run would slow it to the viewer's interval, so the trainer's "play" mode runs a saved policy in its own run for the viewer to join.
- Reward is computed by the trainer from observations; the simulation reports what happened and does not score it.

## Chunk 4 decisions

Agreed with the maintainer on 2026-09-30, while scoping chunk 4.

**Delivery.** Chunk 4 is four PRs: step stages, modular definitions, metabolism, and food ([plan](plan.md)).

**Step stages** ([ADR-003](../../docs/decisions/0003-simulation-step-stages.md), [CDD-001](../../docs/components/simulation/cdd.md#step-stages)):

- A step is a fixed sequence of stages, and every new system is placed in one: Actions, Interactions, Metabolism, Removal, Ecology, Membership, Commit, then Perception. The order must stay easy to read and adjust, so it is set in one list, and a test compares it with the CDD's table.
- Ordering across stages matters more than within one; conflicting systems within a stage must declare their order.
- One thread per run for now. The maintainer will often train a single agent over sequential runs, where parallelism across runs does not help, so multithreading inside a run should stay possible; the ambiguity checks and per-system random streams keep it a configuration change. To revisit once a step does enough work to measure.
- Energy does not decay while paused: a pause runs no stages.
- The word *stage* was chosen during implementation because CDD-001 already calls setup, collection, and execution *phases*.

**Modular definitions:**

- Layouts and ecologies are separate files, each with its own IDs. An environment file names the layout and the optional ecology it combines. The maintainer wants this flexibility early, and expects more axes of control later, so the format stays modular.
- An **ecology sets the properties of non-agent things**, such as a berry's nutrition, as well as its rules, so food can be tuned across training environments easily. A consequence: the same kind can be worth different amounts in different environments, and two differently nourishing foods in one environment need two kinds.
- **The agent kind leaves the environment**, which the SADD's extension boundaries already required: environment definitions do not declare agent types. Every agent gets the built-in `agent` kind until species arrive (M3); eventually spawning will say which kind an agent gets.

Details agreed on 2026-10-03, while scoping 4.2:

- **Files.** Layout files are in `agora-env/environments/layouts/`, and environment files stay in `agora-env/environments/`, named after the catalog entry. IDs are file names, so a layout and an environment may share one.
- **Two-step loading.** Layouts load first, each checked once whether or not an environment uses it; an environment file then names its layout by ID, and an unknown ID (a missing referenced file) is an error naming it. Each error belongs to one file.
- **Ecology files wait for 4.4**, when they first have properties and rules; an environment with no ecology is allowed. 4.2 adds no `ecology` field, so an environment file has only `layout`.

**Metabolism and exertion:**

- Metabolism is an agent property. Until capability declarations (chunk 6), every agent gets a built-in default metabolism. (Revised on 2026-10-12: nothing is defaulted, and an agent has a metabolism only if its agent definition gives it one; see [chunk 4.3 details](#chunk-43-details).)
- Actions add the effort they spend to an **exertion** component, and each action owns its cost: a move adds effort per cell moved, and a failed move adds none. The Metabolism stage converts exertion to energy with the metabolism's rate (1 for now), applies decay, clears exertion, and then checks for starvation, after every energy change in the step. Metabolism therefore never needs to know which actions exist, and a later fatigue sense (M4) can read the same exertion.

### Chunk 4.3 details

Agreed with the maintainer on 2026-10-12, while scoping 4.3:

- **Almost nothing is defaulted.** Agents have a capability only when they are spawned with it, and clients are explicit about what their agents can do. This replaces the built-in default metabolism agreed on 2026-09-30.
- **A catalog of premade agents** instead of capability declarations for now. The bundled catalog's first entry is a simplified `forager` with only a metabolism, so 4.3 does not need the capability declaration feature (chunk 6). A spawn names a catalog entry in a required `agent` field; an unknown one returns `unknown_agent_definition`. The term is **agent definition**, matching layout and environment definitions.
- **Easy to write by hand.** Agent files are TOML whose tables are capabilities. SPEC-008 has a capability reference table, checked against the loader by a test, and an unknown capability or field is an error naming the supported ones.
- **Spawning a default agent with added capabilities** is wanted, but later, with chunk 6.
- **Stored agents** live on the server; clients that keep their own definitions do so on their side. A **browsable catalog**, which a client or a person can filter by capability, is wanted eventually. Neither is scheduled yet; the [roadmap](../../docs/roadmap.md#later-when-needed) places them.
- **Energy is in the observation now**, as `energy` at full precision, for agents with a metabolism (protocol 0.8.0).
- **Placeholder numbers:** decay 0.005 per step, move effort 0.005 per cell, rate 1, starting energy 1. A forager starves after about 200 idle steps or about 100 moving. The maintainer wants help tuning them if they get in the way of training.
- **Push ordering:** `submitted`, then `agent_removed` for each removed agent, then the step's `observations`.
- **Choices made in implementation:** the client library's observation stream became an agent event stream carrying observations and removals in server order (`AgentEvents`, `AgentEvent`), because a session whose last agent starves receives no further observations to attach a removal to. The demo leaves once all its agents are removed. Effort was first recorded only for agents with a metabolism; on review (2026-10-15) the maintainer chose to have every agent record it, with only agents with a metabolism spending it as energy.

### Chunk 4.4 details

Agreed with the maintainer on 2026-10-15, while scoping 4.4:

- **Ecology files** in `agora-env/environments/ecologies/`, with an `items` table of item properties (`nutrition` for now) and a `maintain` table of counts. An environment file names one with an optional `ecology` field. Loading order is kinds, layouts, ecologies, then environments.
- **Diets are a separate capability**, `[diet] id = "<diet>"`, naming a diet file in `agora-env/diets/`, because a few simple diets will likely be shared by many kinds of agent. A diet file maps item kinds to efficiencies. A diet needs a metabolism. The forager's diet is `berries`.
- **Viewers get items on the wire now**: `items` in views, protocol 0.9.0. The viewer draws them in chunk 8.
- **An agent eats the food in its cell whether it moved there or stayed.**
- **Eaten food is replaced in the same step**, with no respawn delay for now. The maintain rule also places the items when the run is created, so they are present during setup, and it draws from its own random stream so food placement does not change spawn or shuffle draws.
- **Bundled:** a `forage-10x10` environment (the empty layout with the `scattered-berries` ecology: 12 berries of nutrition 0.25). Existing environments keep no food. Numbers are placeholders for chunk 11.
- Agents do not see food until sight (chunk 5); they notice it only through their energy rising.

**Direction, not yet designed:**

- Agents will eventually take several actions per step, such as moving and talking, with some actions exclusive. The candidate model is **action channels**: at most one action per channel per step, and actions in different channels combine. Exclusivity is hard to pin down with few actions, so it is a direction to design towards, not a requirement.
- Eating may become an **explicit action**, so an agent can choose whether to eat. It stays automatic for now to make training easier, possibly kept later as an option.

## Revision on 2026-12-17

Agreed with the maintainer while reviewing the project's direction against its new [principles](../../docs/principles.md). Where this differs from the decisions above, this section applies. Milestone numbers above are the earlier ones.

- **Reach a learning result sooner.** Capability definitions (chunk 6) and the Rust flattener (chunk 7) leave M2. The Python client converts observations to arrays by hand.
- **Foraging stays the first task.** It exercises the whole loop, has a clear score, and gives agents a reason to act in later scenarios, such as food behind a door.
- **Score food eaten within a fixed step limit,** with survival as a second score. Until scenarios report metrics (M3), the trainer counts food from observations: the agent moved onto a cell where it saw food it can eat.
- **Compare with a random and a scripted agent.** The first shows whether anything was learned, and the second roughly what good play looks like.
- **Train in two stages.** Stable-Baselines3 PPO comes first, to show that the environment, observations, and reward work. Our own small PyTorch PPO follows and must score about as well, which helps find mistakes in it. Later experiments use our own, because the maintainer wants to see and change how training works, and to train several agents together.
- **Clients can set and see seeds,** so models can be scored on seeds they did not train on.
- **The simulation may run on the maintainer's home server while training runs on the desktop,** which has the GPU. Small models may train faster with everything on the desktop, so both are measured.
- **Rooms move to M3,** with generated layouts.

### Evidence for the food settings

A quick Python approximation of the proposed `forage-10x10` rules (not the real simulation), with 300 episodes per row and a limit of 2000 steps. The scripted agent walks to the nearest food within 5 cells and otherwise moves at random.

| Berries kept | Random: median steps survived | Random: food per 100 steps | Scripted: reached the limit | Scripted: food per 100 steps |
| --- | --- | --- | --- | --- |
| 12 | 465 | 4.8 | 100% | 45.3 |
| 6 | 183 | 2.4 | 100% | 31.2 |
| 2 | 113 | 0.8 | 67% | 13.5 |

There is plenty of room for learning to show. With 12 berries, survival stops telling good agents apart, so food eaten is the better score there. About 2 berries looks like a useful sparse setting. Check both in the real simulation when tuning (chunk 11).

## Settled with features

- The exact energy numbers (decay, move effort, nutrition) and food counts per environment, tuned for training.
- Capability definition format and how the server publishes it.
- Whether `leave_run` keeps pending requests, and the exact closure reasons.
- Whether energy decay continues while paused: no, settled with the step stages (a pause runs no stages).
