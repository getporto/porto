# Agent instructions

Read the [vision](docs/vision.md), [architecture](docs/architecture.md), [specification](docs/specification.md), [roadmap](docs/roadmap.md), [Integration Recipe design](docs/recipes.md), and [security model](docs/security-model.md) before editing.

- Prioritize framework-aware integration and the Recipe Engine. Native package management supports integration. Follow the approved milestone order; document architectural changes and keep planned behavior separate from implemented behavior.
- Keep project code, comments, documentation, website copy, and default CLI messages in English. Leave localization for a dedicated i18n effort.
- Preserve Porto's identity and stack: **All packages. One port.**, `getporto.dev`, `porto-cli`, `porto`, MIT, stable Rust edition 2024, Clap, Cargo workspace, Astro + Starlight on Cloudflare Pages, GitHub Releases and crates.io, and Tauri for a future desktop app.
- Keep the CLI thin and business logic reusable. Prefer small modules and simple interfaces; justify each dependency and any new crate. No mandatory account, telemetry, database, or backend.
- Native managers own dependency resolution and native manifest/lockfile updates. Never overwrite native lockfiles manually, guess ambiguous targets, or infer cross-ecosystem package equivalence from names. Support basic commands without a Porto project manifest.
- Treat Integration Recipes as untrusted data. Separate planning from execution, fail closed on ambiguity or unsupported edits, scope filesystem writes, use explicit argv, and require plan-bound approval for sensitive operations. No arbitrary recipe scripts, shell interpolation, or destructive Git recovery.
- Use temporary fixtures and mock executables. Never test native mutations against a developer's real project. For Rust changes run formatting, check, tests, and Clippy; report failures and untested platforms. Update the specification and README when behavior changes.
- Preserve unrelated edits. Cite primary sources for competitive claims and date the research. Never publish packages, create releases, or deploy infrastructure without explicit approval.
