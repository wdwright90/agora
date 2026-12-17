---
id: SPEC-008
status: draft
owner: maintainer
parents: [CDD-001]
packages: [agora-env]
---

# Agent definitions

## Purpose and scope

This spec defines agent definitions, as described in the [simulation CDD](../cdd.md#second-milestone-design): the capabilities an agent is spawned with, the TOML files they are written in, the diet files they share, and the definitions bundled with Agora. Agents have almost nothing by default. An agent has a capability only when its definition lists it, so clients choose the capabilities they use. Agent definitions are separate from environments ([SPEC-007](environment-definitions.md)), as the SADD's [extension boundaries](../../../architecture/sadd.md#extending-agents-and-environments) require. The server's agent catalog is built from the bundled definitions ([SPEC-003-R01](../../server/specs/sessions-and-runs.md#catalog-and-identifiers)), and the simulation takes a definition when it spawns an agent ([SPEC-001-R03](lifecycle-and-movement.md#spawning)).

It is extended feature by feature. Not yet covered, and not implemented:

- capabilities other than metabolism and diet, such as sight and moving; every agent can currently move
- negative diet efficiencies, such as poison, and diets with several nutrients
- versioned capability declarations published by the server (AGORA-005 chunk 6), which will replace this file format and become the form clients send
- spawning a catalog agent with capabilities added, or a bare agent with capabilities listed (chunk 6)
- browsing the agent catalog and filtering it by capability
- agent definitions stored on the server and reused later; clients that keep their own definitions do so themselves
- species, which will give agents their own kinds (M3); every agent has the built-in `agent` kind

## Terminology and preconditions

- **Capability:** something an agent has, such as a metabolism, with its own parameters.
- **Agent definition:** the capabilities an agent is spawned with. A definition with no capabilities is a **bare** agent.
- **Agent file:** an agent definition written as TOML. Its ID is its file name without the extension.
- **Diet:** the item kinds an agent can eat, each with an **efficiency**: the share of an item's nutrition ([SPEC-007-R08](environment-definitions.md#ecology-files)) the agent gains by eating it. Diets are named, so many agent definitions can share one.
- **Diet file:** a diet written as TOML. Its **diet ID** is its file name without the extension.
- **Bundled agent:** an agent definition compiled into Agora, named by its agent catalog entry ID.

## Requirements

### Agent files

- **SPEC-008-R01:** An agent file is a TOML document whose top-level tables are capabilities, each named as in the capability reference (R02). An agent has exactly the capabilities its file lists, and an empty file is a bare agent. Nothing is filled in by default.

### Capability reference

- **SPEC-008-R02:** These are the supported capabilities and fields. Every field of a listed capability is required. This table is checked against the loader, so it lists exactly what an agent file can contain.

  | Capability | Field | Type | Range | Meaning |
  | --- | --- | --- | --- | --- |
  | `metabolism` | `decay` | number | ≥ 0 | Energy lost every step. |
  | `metabolism` | `rate` | number | ≥ 0 | Energy lost per unit of effort spent by the agent's actions. |
  | `diet` | `id` | string | a loaded diet ID | The diet the agent eats by ([R07](#diets)). |

  **`metabolism`** gives the agent energy, from 0 to 1. Energy starts full, falls each step by `decay` plus the step's effort × `rate`, and at 0 the agent starves and is removed ([SPEC-001-R22 to R25](lifecycle-and-movement.md#metabolism)). The agent perceives its energy. An agent without a metabolism has no energy and never starves.

  **`diet`** lets the agent eat the items its diet lists ([SPEC-001-R29](lifecycle-and-movement.md#items-and-eating)). It requires a metabolism. An agent without a diet eats nothing.

### Validation

- **SPEC-008-R03:** A file that is not TOML, that names a capability or field the reference does not list, or that leaves out a field or gives it the wrong type, is rejected. The error for an unknown capability or field names the supported ones, so a typo shows what could have been written.
- **SPEC-008-R04:** Every number must be finite and at least 0; a value outside that range is rejected, naming its capability and field. TOML integers are accepted where numbers are expected.

### Diets

- **SPEC-008-R06:** A diet file is a TOML document whose keys are item kind IDs, each with its efficiency as a number. Loading takes a kind registry. Each key must name an item kind in the registry, and each efficiency must be finite and at least 0; TOML integers are accepted. A kind the diet leaves out has efficiency 0, so it is inedible, and an empty file is a diet that eats nothing. Invalid TOML and a value that is not a number are rejected, as are an empty kind ID, an unknown kind, and a kind that is not an item, naming the kind, and an efficiency out of range, naming the kind. An example:

  ```toml
  berry = 1.0
  ```

- **SPEC-008-R07:** The `diet` capability names a diet by its diet ID. Loading an agent file takes the diets already loaded, by diet ID, and does not read diet files itself. A diet ID that is not among them, including an empty one, is rejected, naming the ID. A definition with a diet and no metabolism is rejected, when it is loaded and when it is checked.

### Bundled definitions

- **SPEC-008-R05:** Agora bundles these agent definitions and diets, compiled into the program. Agent files are in `rust/agora-env/agents/` and diet files in `rust/agora-env/diets/`, each named after its ID with a `.toml` extension, and every file in those directories is bundled. Loading the bundled definitions with a kind registry loads every bundled diet first, including any that no agent uses, and then each agent in catalog order. A failure names the file that failed. All of them load with the built-in kinds.

  | Diet | Efficiencies |
  | --- | --- |
  | `berries` | `berry` 1 |

  | ID | Capabilities |
  | --- | --- |
  | `forager` | `metabolism` with `decay` 0.005 and `rate` 1; `diet` `berries` |

  The forager's numbers are placeholders, to be tuned for training in AGORA-005 chunk 11. Standing still with no food, it starves after about 200 steps; moving every step, after about 100.

## Interfaces and data

`agora-env` implements this spec. `AgentDefinition` holds an optional `Metabolism` and an optional shared `Diet`; `AgentDefinition::default()` is a bare agent. `AgentDefinition::from_toml` loads and checks a file against a map of loaded diets, `to_toml` writes one, naming the diet by ID, and `check` checks a definition built in code. `Diet::from_toml` loads a diet file, `Diet::check` checks a diet against a registry, and `Diet::efficiency` gives a kind's efficiency. `agora_env::bundled::DIETS` and `AGENTS` list the bundled files' IDs and sources, and `bundled::agents` loads them. Errors are `AgentDefinitionError`, `DietError`, and `BundledError::Diet` and `BundledError::Agent`.

## Acceptance criteria and verification

Tests are in `rust/agora-env/tests/agent_definitions.rs`. Each test name starts with the requirement ID it checks.

| Requirement | Check and expected outcome | Test |
| --- | --- | --- |
| R01 | A file loads with only its listed capabilities; an empty file is a bare agent; definitions, including one with a diet, round-trip through their files. | `r01_*` |
| R02 | The capability reference table lists exactly the capabilities and fields the file format supports. | `r02_*` |
| R03 | Unknown capabilities and fields are rejected with errors naming the supported ones; missing and mistyped fields, including a diet without an ID, and invalid TOML are rejected. | `r03_*` |
| R04 | 0 and positive numbers, including integers, load; negative, NaN, and infinite values are rejected, naming the field; `check` applies the same rule. | `r04_*` |
| R05 | The bundled lists are the forager and the berries diet, and the forager loads with its metabolism and diet; every file in the agents and diets directories is bundled; a failing diet is named. | `r05_*` |
| R06 | A diet file loads its efficiencies, with an unlisted kind at 0, an empty diet, and integers; unknown, non-item, and empty kinds, out-of-range efficiencies, and non-numbers are rejected. | `r06_*` |
| R07 | The diet capability uses the named diet; unknown and empty diet IDs are rejected, naming the ID; a diet without a metabolism is rejected on loading and checking. | `r07_*` |

## Open questions

- The capability declaration format of chunk 6, and how this file format and the bundled definitions move to it.
- How a stored or catalog agent is combined with added capabilities, and what happens when both set the same one.
- Where server-stored agent definitions live, who owns them, and how they are named; expected with authentication (M6) or later.
- Whether energy's starting level becomes a parameter.
- Whether an agent file may also write a diet inline rather than naming a diet file.
