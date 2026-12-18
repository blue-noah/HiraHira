# 5. Tests and quality gate

## Status

Accepted

## Context

The goal is all-round excellence, verified and not merely declared.

## Decision

Every PR goes through CI, and a PR that does not pass it is not merged:

- `rustfmt` and `clippy` with the `pedantic` rules, zero warnings.
- `unsafe` forbidden in the whole workspace.
- 100% coverage of lines, regions and functions (`cargo llvm-cov`).
- Mutation testing of the core (`cargo mutants`): no mutant surviving or timing out.
- `cargo deny`: licences, security advisories, origin of the dependencies.
- Lint, tests and release build of the binary on macOS.

Tests are written in BDD style: the name states the rule, the body the situation, the action and the outcome.

## Consequences

- Thresholds for fps, latency and binary size are added after measuring them on the first prototype; the reference device is a Raspberry Pi.
- The code that talks to the GPU and the window (`hirahira_render/src/gpu.rs`, crate `hirahira`) is excluded from coverage: it stays thin, and drawing is checked with the `snapshot` example, which plays an automatic game and saves the frames as PNG without opening windows:
  `cargo run --release -p hirahira_render --example snapshot -- <folder>`.
- CI runs only the checks that concern the changed files: mutation testing if the core changes, lint, tests and macOS if the Rust code changes, the browser version and the Amiga version if they change. If CI, the toolchain, `Cargo.toml`, `Cargo.lock` or the lint and deny rules change, everything runs, and everything also runs once a week. On `main` the only required check is the `ci-ok` job: it passes if every job passed or was not needed, and fails if something broke, including the choice of jobs itself.
- Mutation testing of the core is split into four parts that run together.
- A loop that a mutant could make infinite has an explicit limit, so the mutant is caught instead of timing out.
