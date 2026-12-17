# Principles

Status: accepted by the maintainer on 2026-12-17. This page outranks every other design document. If another document conflicts with it, report the conflict and fix that document.

## Purpose

Agora is a research testbed for learning how different agent models, and changes to them, behave in a simulated environment. The maintainer uses it to learn how to train agents well and to watch what they learn, including whether several agents develop coordination nobody programmed.

The simulation should become deep and detailed, because richer worlds allow more interesting behavior. Depth serves the research: add it when a scenario needs it.

## Principles

Each principle has a check to apply when designing or reviewing a change.

1. **Agora does not know what a model is.** The simulation and server deal in observations and actions. Model structure, learning, inference, memory, and reward belong to clients.
   *Check:* could a scripted bot, a recurrent network, and a language model all take part without a server change?

2. **Experiments are comparable and repeatable.** A scenario fixes everything except the model: environment, agent bodies, seeds, step limit, and metrics. Clients can choose seeds and always learn which one was used.
   *Check:* can two models be scored on the same scenario and the same seeds, including seeds neither trained on?

3. **Agora reports; trainers reward.** Scenarios report metrics, such as food eaten or time a door was open. Trainers decide whether and how to turn them into reward. Metrics travel separately from observations, so a trainer can use them without the agent perceiving them.
   *Check:* does the change add a fact, or a judgement about what is good?

4. **Agents perceive; they are not told.** An observation contains what the agent could sense or feel. Anything else a trainer or person needs goes through metrics or views.
   *Check:* would this information make sense from inside the agent's body?

5. **Environments are data, written by hand or generated.** Changing a layout, item, or scenario needs no Rust change or rebuild. New mechanics may need Rust. Generated environments use the same format as handwritten ones and can be recreated from their configuration and seed within the same build.
   *Check:* can a person write one in a text editor, and can a generator produce the same kind of thing?

6. **Watching is a research tool.** Some behavior, such as coordination, cannot be judged from a score alone. A person can watch any run, and watching does not change its results. Slowing a run down is a deliberate choice, not a side effect of looking.
   *Check:* can someone see why a score came out as it did?

7. **Simulation, training, and viewing can run on different machines.** Near-term use is a trusted home network, with runs hosted on a server and watched from a desktop. Training speed is measured, not assumed.
   *Check:* does it work headless and across the network, and what does it do to steps per second?

## Non-goals for now

Work on these only when the maintainer asks:

- Access from outside a trusted network, accounts, and permissions.
- Preventing clients from cheating. A client that cheats only spoils its own experiment.
- Backward compatibility of protocols, files, or recordings. Breaking changes are welcome when they improve the project.
- A general-purpose game engine, or realism that no scenario uses.

## How this guides development

- **Reach a learning result early.** Prefer the smallest change that lets a model be trained, scored, or watched in a new way over completing a platform layer.
- **Let scenarios pull features in.** A new mechanic should name the scenario that needs it.
- **Say each thing once.** Link to the document that owns a rule instead of restating it.
- **Keep unbuilt designs short.** Detail is written with the feature, when there is something to test it against.
