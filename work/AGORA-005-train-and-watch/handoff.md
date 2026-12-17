# Handoff

Checkpoint: 2026-10-15. Chunks 1 to 3 and 4.1 to 4.3 are merged (#17 to #22). Chunk 4.4, food, is in review as [#24](https://github.com/wdwright90/agora/pull/24) from branch `feature/food`.

## Resume here

The maintainer approved opening the 4.4 PR on 2026-12-17. After it merges, chunk 4 is complete. Next, as agreed on 2026-12-17: a testing-strategy PR (a black-box Python acceptance suite written from the principles and contracts by a separate test agent, plus tests for two gaps found by mutation testing: released runs leaving the server's run registry, and a viewer re-claiming pacing control it already holds), then agree the scope of chunk 5 (sight).

## Chunk 4.4: food

Agreed scope (2026-10-15, [context](context.md#chunk-44-details)): ecology files with item properties and the maintain rule, named by an optional `ecology` field on environment files; diets as a separate `diet` capability naming a shared diet file; automatic eating in the Interactions stage, including by an agent that stays; eaten food replaced in the same step; items in views on the wire (protocol 0.9.0); a bundled `forage-10x10` environment.

Choices made in 4.4, open to review:

- **The maintain rule also runs when the run is created**, so food is present during setup, and it draws from a new random stream (3) so food placement never changes spawn or shuffle draws.
- **Items are placed only in cells with no agent and no item**, so a replacement never lands under the eater; an agent can still spawn onto food during setup and eats it in the first step.
- **Per kind, in kind ID order**, the rule places items until the count is reached, and places fewer when cells run out.
- **The eaten record is only on agents with a diet**, counting items per kind; it is reflected for inspection and not observed.
- **Ecology and diet validation live in `Ecology::check` and `Diet::check`**, used by loading and by `Environment::with_ecology`, so an environment built in code is checked too.
- **The diet file is a flat table** (`berry = 1.0`), as shown when the format was agreed; adding fields later would need a nested form.
- **Names:** the ecology is `scattered-berries` and the diet `berries`.
- **The viewer and demo still create runs on `empty-grid-10x10`**; the viewer does not draw items until chunk 8.

Contents:

- `agora-env`: `Ecology`, `ItemProperties`, `EcologyError`; `Diet`, `DietError`; `AgentDefinition::diet`, `AgentDefinitionError::{UnknownDiet, DietWithoutMetabolism}`; `Environment::{with_ecology, ecology}`; `DefinitionError::{UnknownEcology, Ecology}`; `bundled::{ECOLOGIES, DIETS}`, `bundled::agents(kinds)`, `BundledError::{Ecology, Diet}`; `environments/ecologies/scattered-berries.toml`, `environments/forage-10x10.toml`, `diets/berries.toml`, and the forager's diet.
- `agora-sim`: `Item`, `Diet`, and `Eaten` components; the Ecology resource and ecology stream; the `eat` (Interactions) and `maintain_items` (Ecology, and at creation) systems; `ItemView` and `ViewState::items`.
- `agora-protocol` 0.9.0: `View::items`, `ItemView`; fixtures updated with `items`, two valid fixtures with items, and four new invalid fixtures.
- `agora-server`: the `forage-10x10` catalog entry (`FORAGE_10X10`), items in views, agents loaded with the built-in kinds.
- `agora-viewer`: compiles with the new view field.
- Docs: SPEC-001 (R01, R16, R17, R21 updated; R27 to R30 new); SPEC-007 (R02, R06, R07 updated; R08 new); SPEC-008 (R02, R05 updated; R06, R07 new); SPEC-002 (0.9.0, R12); SPEC-003 (R01); SPEC-005 scope note; SPEC-006 scope; CDD-001, CDD-002; the SADD; `rust/README.md`.
- Records: context (4.4 details, and the corrected 4.3 effort note), plan, work index, and this handoff.

Verification, in `rust/`:

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo doc --no-deps --workspace` with `RUSTDOCFLAGS=-D warnings`: all passed.
- `cargo test --workspace`: 229 passed, one full run.
- Relative Markdown links and anchors in the changed docs resolve (local script).
- Not done: a manual run with the viewer and demo clients.
- Rechecked on 2026-12-17 after review: the same checks passed, and the protocol spec's stated version (0.9.0) and CDD-001's contracts note were corrected.

## State

- M1 is complete and in `main` ([AGORA-004](../AGORA-004-first-milestone/handoff.md) has its follow-ups, several of which are now scheduled in the roadmap).
- Chunk 4.3's choices are recorded in #22 and SPEC-008; 4.2's in #21 and SPEC-007; 4.1's in #20 and ADR-003; chunk 3's in #19 and SPEC-007; chunk 2's in #18 and SPEC-006; chunk 1's in #17 and SPEC-003.
- Design decisions are recorded in the SADD's [second milestone](../../docs/architecture/sadd.md#second-milestone-train-and-watch) section and CDD-001, with the reasoning and wire sketches in [context.md](context.md).
- The maintainer wants help tuning the energy and food numbers if they get in the way of training (chunk 11).
