# Plan

The M2 chunks, in delivery order. Each is one or two PRs, agreed before implementation. The plan was revised on 2026-12-17 ([context](context.md#revision-on-2026-12-17)). Chunks keep their original numbers because other documents refer to them, so the numbers are not in order.

| # | Chunk | Contents | Status |
| --- | --- | --- | --- |
| 1 | Run lifecycle | `leave_run`, `close_run`, the `run_closed` push, closing a setup run whose creator expires or leaves, sequential sessions per connection | merged (#17) |
| 2 | Registry and appearance | registered kinds (terrain, items, creatures) with appearance as the single source of truth; `Reflect` on simulation components (ADR-002) | merged (#18) |
| 3 | Environment definitions | layout and ecology rules as data, in a data-only environment package; catalog entries built from definitions | merged (#19) |
| 4 | Metabolism and food | four PRs, agreed on 2026-09-30 ([context](context.md#chunk-4-decisions)): **4.1** step stages ([ADR-003](../../docs/decisions/0003-simulation-step-stages.md)), moving step execution onto a Bevy schedule with no behavior change; **4.2** modular definitions: separate layout and ecology files named by environment files, and the agent kind removed from definitions; **4.3** metabolism: energy, exertion, decay, starvation with removal and the `agent_removed {reason}` push (moved from chunk 1, which had no producer for it), energy in observations, and an agent catalog with a premade `forager` in place of a built-in default metabolism ([4.3 details](context.md#chunk-43-details)); **4.4** food: ecology files with item properties such as nutrition, food items, diets, automatic eating, the maintain rule, and items in views ([4.4 details](context.md#chunk-44-details)) | 4.1 merged (#20); 4.2 merged (#21); 4.3 merged (#22); 4.4 in review (#24) |
| 5 | Sight | line of sight, the three-slot structured grid, edges as walls, radius as a sight stat | planned |
| 12 | Seeds | a client can supply a run's seed, and is told which one was used | planned |
| 9 | Python client library | asyncio client, protocol types, and a hand-written conversion from observations to named arrays | planned |
| 10 | Training | **10.1** the Gymnasium environment, the random and scripted agents, and evaluation over fixed seeds; **10.2** Stable-Baselines3 PPO over parallel runs, with checkpoints and a play mode for the viewer; **10.3** our own small PPO in PyTorch, checked against 10.2 | planned |
| 13 | Speed and home server | running the server headless on another machine; steps per second with everything on the desktop and with the simulation on the server; a decision on batching, encoding, or run reuse | planned |
| 8 | Viewer | walls, and food and agents drawn from their appearance; an agent's energy in the panel; watching a run without slowing it | planned |
| 11 | Environments and acceptance | open field and sparse field tuned; the acceptance criteria checked; the watch-it demonstration | planned |
| 6 | Capability definitions | sight, energy, and move declared with their output layouts, published by the server; spawning a catalog agent with capabilities added, or a bare agent with capabilities listed | moved out of M2 |
| 7 | Rust client flattener | named arrays per sense; the reference implementation for the shared fixtures | moved out of M2 |
