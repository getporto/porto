# Contributing

Read [AGENTS.md](AGENTS.md), the [vision](docs/vision.md), the [architecture](docs/architecture.md), and the [roadmap](docs/roadmap.md). Discuss changes to the execution contract, trust model, schema, or workspace before implementation. Keep changes small and use English for code, comments, documentation, website copy, and default CLI messages.

| Area | Contribution expectations |
|---|---|
| Core and CLI | Put policy and typed models in reusable libraries; keep the CLI focused on parsing, interaction, and reporting. Document changed behavior and proposed interfaces distinctly. |
| Package Manager Adapter | Include upstream command references and a tested per-operation capability matrix. Validate operands, working directory, status handling, and native manifest/lockfile behavior using mocks first. |
| Framework Detector | Cite supported framework markers and version evidence. Include supported, unsupported, missing, and conflicting version fixtures; never evaluate project code during discovery. |
| Registry Provider | Document source identity, API/license assumptions, freshness, privacy, and integrity. Default to mocked responses; do not silently substitute package sources. |
| Integration Recipe | Follow the [proposed authoring and review workflow](docs/contributing-recipes.md). Prefer existing typed operations; request a reviewed framework transformation for unsupported edits. |

Use temporary project copies and mock executables; real installs are opt-in and run only against disposable fixtures. See the [fixture policy](tests/README.md). Security review is required for operations, new executable paths, trust boundaries, or file mutation. Report sensitive findings through [SECURITY.md](SECURITY.md).

For Rust changes run:

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

For website copy, run the [static build](apps/website/README.md) and check affected links. Cite primary sources and research dates when making competitive claims. Keep secrets, dependencies, and generated build output out of contributions.
