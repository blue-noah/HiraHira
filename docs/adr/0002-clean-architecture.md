# 2. Layered clean architecture

## Status

Accepted

## Context

Clean architecture and clean code are basic requirements of the project. The rules must stay testable without a window, GPU or audio, and rewritable for other machines.

## Decision

The workspace is split into crates, with dependencies pointing only towards the centre:

| Crate | Role |
| --- | --- |
| `hirahira_core` | domain: rules, field, pairs, chains, score, seasons |
| `hirahira_game` | application: session, scene and animations, audio synthesis, ports (traits) |
| adapters | implement the ports: `wgpu`, `winit`, `cpal` |
| `hirahira` | binary, composition root: creates the adapters and wires them together |

In the code: dedicated types instead of bare numbers (`Column`, `Row`, `Blossom`), small functions, no global state, no runtime `panic` in the core.

## Consequences

- A new rule is always born in the core, with its tests.
- The adapters stay thin: a game decision in an adapter is a defect.
- Crates are created when they are needed; today only `hirahira_core` exists.
