# Roadmap

Accepted by the maintainer on 2026-12-17, replacing the order agreed on 2026-09-27. Records written before then use the earlier milestone numbers.

Milestones follow the [principles](principles.md). Each one ends with a question answered about agents, not only a feature delivered. Work is delivered as small PRs under a task record in [work](../work/index.md), and detailed requirements are written with each feature.

## M1 — First usable milestone (complete)

An empty grid, two connected agents moving, and the viewer showing them. Delivered by [AGORA-004](../work/AGORA-004-first-milestone/brief.md) and accepted on 2026-09-27.

## M2 — First learning loop (active)

**Question: can a model learn to forage here, and how fast can we train it?**

Foraging comes first because it is simple enough to debug, has a clear score, and gives agents a reason to act in every later scenario. [AGORA-005](../work/AGORA-005-train-and-watch/plan.md) tracks the work:

1. **Food:** finish the work in progress.
2. **Simple sight:** a square window with walls blocking the view. The format is written by hand; generated capability definitions wait.
3. **Seeds:** a client can supply a run's seed and is told which one was used.
4. **Python client and baselines:** a Gymnasium environment, a random agent, and a scripted agent that walks to the nearest food it sees.
5. **Training in two stages:** first Stable-Baselines3 PPO, to show that the task can be learned; then our own small PPO in readable PyTorch, checked against it. Later experiments use our own trainer, with Stable-Baselines3 as a reference.
6. **Speed check:** measure steps per second with everything on the desktop, and with the simulation on the home server and training on the desktop. Find what limits each, then decide whether to batch messages, use a binary encoding, or reuse runs between episodes.
7. **Viewer:** draw walls and food, and watch a run without slowing it.

Done when:

- Both trainers clearly beat the random agent on seeds they did not train on, in an open field and one with sparse food. Scores are reported beside the scripted agent's.
- Our own trainer scores about as well as Stable-Baselines3.
- A person can watch an untrained and a trained agent and see the difference.
- The server runs headless on another machine in the home network, with the trainer and viewer connecting to it.
- Training speed is measured and recorded, with a target agreed for M3.

## M3 — Scenarios and fair comparison

**Question: does giving a model memory change how it behaves?**

- **Scenario files** that combine an environment, agent bodies, a step limit, seeds, and metrics.
- **Metrics** reported to trainers separately from observations.
- **Environments loaded from files** while the server runs, without a rebuild.
- **Procedural layouts and items:** seeded generators with ranges for size, walls, rooms, and item placement.
- **An evaluation command** that runs a saved model over fixed seeds and reports its scores and their spread.
- **A second architecture:** a recurrent network, compared with the first.

Done when both models have been trained on generated layouts and scored on the same unseen ones, over several training runs each, and a scenario where memory should help shows whether it does.

## M4 — Coordination

**Question: can agents learn to hold a door open for each other, and does it carry over to a new environment?**

- **Several learning agents** in one run, with shared or separate models.
- **Switches and doors:** a door that stays open only while an agent stands on its switch.
- **The held-door scenario,** generated in many layouts. Food lies behind the door, so one agent must wait for another to benefit.
- **Coordination metrics:** time the door was held, passages made while another agent held it, and how food was shared.
- **Comparisons:** individual or shared reward, and separate or shared models.

Build it up in steps: one agent learns what a switch does, then two agents share a fixed layout, then layouts vary.

Done when:

- A lone agent cannot solve the scenario, which shows that success requires coordination.
- The results of each comparison are recorded, whether or not coordination emerged.
- The best models have been scored and watched in layouts they did not train on.

## M5 — Recording and inspection

**Question: why did the agents do that?**

- Recording and replay, so a rare behavior can be found again and studied.
- An inspector showing what an agent saw and sensed, following [ADR-002](decisions/0002-inspection-and-debug-visualization.md).

A minimal recording may move into M4 if coordination turns out to be hard to catch live.

## M6 — A deeper world

**Question: what new behavior does a richer world produce?**

Candidates, chosen by the scenarios we want next: facing and directional sight, communication between agents, species with different bodies and diets, fatigue and other internal feelings, and generated rules, agent bodies, and difficulty progression.

## Later, when needed

- Access from outside the home network, with authentication.
- Session recovery and response deadlines. Until then, a client that loses its connection starts a new run.
- Generated capability definitions, and a Rust version of the observation-to-array conversion, when more senses or a Rust trainer need them.
- Live editing and a visual environment editor.
- A browsable agent catalog and agents stored on the server.
- Camera-style sight and a 3D world.

## Model ladder

A suggested order for trying architectures. Each step changes one thing, so a difference in behavior is easier to explain.

| Step | Model | What it teaches |
| --- | --- | --- |
| 1 | Scripted and random agents | Baselines, and whether a scenario can be solved at all |
| 2 | Feed-forward network with PPO, first Stable-Baselines3 and then our own | The basic training loop, reward design, and tuning |
| 3 | Recurrent network | What memory adds when an agent cannot see everything |
| 4 | Several agents sharing one model | Whether coordination emerges when others are learning too |
| 5 | Training with a critic that sees the whole world | Whether extra information during training helps agents that act on their own senses |
| 6 | Attention over nearby things, and messages between agents | How model structure and communication affect coordination |

Evolved networks and language-model agents are good side experiments at any point, because they test whether Agora is truly independent of the model.
