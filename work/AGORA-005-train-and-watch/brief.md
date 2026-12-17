# AGORA-005 — Train and watch (M2)

Status: active
Owner: maintainer

## Goal

Answer the [roadmap's](../../docs/roadmap.md#m2--first-learning-loop-active) M2 question: can a model learn to forage here, and how fast can we train it? A Python trainer teaches a neural network to forage, and a person can watch an untrained and a trained agent in the viewer and see the difference.

The goal and plan were revised on 2026-12-17; [context.md](context.md#revision-on-2026-12-17) records why.

## Scope and exclusions

Delivered as small PRs against `develop`, in the order in [plan.md](plan.md). Scope for each PR is agreed before implementation, following the [features and specs workflow](../../docs/workflows/ai-development.md#features-and-specs). The design decisions agreed while planning are in [context.md](context.md).

Out of scope, and planned in later milestones ([roadmap](../../docs/roadmap.md)):

- scenario files, reported metrics, loading environments without a rebuild, generated layouts, and rooms (M3)
- several agents learning in one run, and switches and doors (M4)
- recording and the debug channel (M5)
- facing, sight cones, species, and fatigue (M6)
- generated capability definitions, the Rust flattener, deadlines, session recovery, authentication, and live editing (later, when needed)

## Acceptance criteria

- Both trainers clearly beat a random agent on seeds they did not train on, in an open field and one with sparse food. Scores are reported beside a scripted agent's.
- Our own PPO scores about as well as Stable-Baselines3 on the same task.
- A saved policy can be run in both environments and watched in the viewer, without watching slowing other runs.
- The server runs headless on another machine in the home network, with the trainer and viewer connecting to it.
- Training speed is measured on one machine and across the network, and a target for M3 is agreed.
- Every PR's specs, tests, and documentation are updated together, and its checks pass.

## Dependencies and open questions

- Builds on the M1 components: [CDD-001](../../docs/components/simulation/cdd.md), [CDD-002](../../docs/components/server/cdd.md), [CDD-003](../../docs/components/client/cdd.md), and [CDD-004](../../docs/components/viewer/cdd.md), and on [ADR-002](../../docs/decisions/0002-inspection-and-debug-visualization.md).
- Open points to settle with their features are listed in [context.md](context.md#settled-with-features).
