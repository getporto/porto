# Architecture

## Current workspace

| Crate | Implemented today | Proposed responsibility |
|---|---|---|
| `porto-core` | `Project` model and typed preview-only Integration Plan | Shared target and evidence types, capabilities, operation results, and errors |
| `porto-adapters` | Directory-local detection with read-only framework evidence for Next.js, Astro, Express, NestJS, Fastify, Rust web frameworks, and Go web frameworks; native version probes; typed native operations; manifest-only `list` inspection | Project Intelligence, Framework Detectors, Package Manager Adapters, and framework-specific transformations |
| `porto-recipes` | 320 bundled JSON recipes, local recipe loading/validation, dependency-only planning, Astro/Next.js/Tailwind/Dashild/Filament transformations, static catalog index and signed bundle generation, read-only planning, and approved application | Broader framework-specific wiring beyond dependency recipes and cross-platform execution hardening |
| `porto-registry` | Ed25519 key/signature tooling, signed remote bundle loading, verified local cache, Porto release metadata lookup, and checksum-verified raw release binary fetching | Future package metadata Registry Providers and additional remote recipe distribution schemes |
| `porto-cli` | Clap commands, shared target selection for native operations, manifest list filters, binary self-update replacement, `uninstall`, confirmation, and Integration Plan rendering | Argument parsing, rendering, approval prompts, and exit status; reusable libraries own rules |

Keep the five crates. Put execution beside the Recipe Engine initially, with a small injectable native process boundary; separate planning and execution APIs without creating a crate per concern. Dependency direction is CLI to recipes/adapters/registry, recipes to adapters/core, registry to recipes for bundle validation, and adapters to core. Network transport lives in `porto-registry`; the Recipe Engine consumes validated recipe content without making network requests. Library APIs must be usable by a future Tauri app.

## Proposed components

- **Project Intelligence:** Discover the selected project, languages, native managers, runtime availability, workspace membership, and project capabilities. A **Framework Detector** reports evidence and confidence, including declared versus locked framework versions, without loading project configuration as code. Start with one explicit root; discover ancestors and monorepo members only after boundary and ambiguity rules are tested. Report conflicting evidence; never infer a writable target from directory order.
- **Package Manager Adapter:** Map supported operations to native executables and argument vectors. Expose capabilities per manager, version, and operation, including locked installs and lifecycle controls where supported. Targets are Composer, Cargo, Go Modules, npm, pnpm, Yarn, and Bun; detection is broader than initial integration support. Python, Ruby, Dart, Java, and .NET are possible later.
- **Registry Provider:** Read canonical package metadata from existing sources such as Packagist, crates.io, npm Registry, and Go module infrastructure. Ferry is an optional mapping source after contract validation. [Native metadata and recipe distribution](registry.md) have separate identities and trust policies.
- **Recipe Engine:** Discover candidates from bundled, local, or verified remote recipe snapshots; validate schema, compatibility, parameters, and preconditions; resolve a unique recipe; build an ordered Integration Plan; detect conflicts; report integration state from observed evidence. Search queries a bundled/local metadata index or a verified signed remote bundle.
- **Execution Engine:** Apply approved structured operations in order using explicit roots, bounded writes, and native invocations. Handle failures, cancellation, Verification, and recovery reporting. Undo Porto-owned file changes only where safe; external effects may remain.
- **CLI:** Present detected context, conflicts, plans, prompts, and results. An approval authorizes a particular plan, rather than a recipe name or an entire source.

## Integration lifecycle

```mermaid
flowchart TD
    A[Discover project] --> B[Detect languages and frameworks]
    B --> C[Resolve canonical package and compatible recipe]
    C --> D[Validate compatibility and trust]
    D --> E[Generate Integration Plan]
    E --> F[Preview changes and conflicts]
    F --> G[Approve applicable operations]
    G --> H[Recheck preconditions and execute]
    H --> I[Run Verification]
    I --> J[Report outcomes and recovery information]
    F --> K[Dry-run ends without execution]
    H --> J
```

The implemented Integration Plan records the root, declared framework evidence, recipe identity and revision, whether the recipe came from the bundled catalog or a local file, selected manager, typed operations, notes, and planned Verification. Local recipe files are bounded data validated by the same schema and capability checks; they cannot inject commands or code. Preview shows known edits and identifies native effects that cannot be predicted. Express, NestJS, Fastify, Rust, Go, and additional Astro/Laravel recipes are explicitly dependency-only plans that delegate to the native manager and leave application wiring untouched; Astro integrations, Next.js Tailwind, Dashild, and Filament use reviewed typed transformations or framework CLIs with collision and preconditions. The CLI asks for approval; the recipe library rebuilds the plan before execution, revalidates after native installation, and reports completed file edits and passive Verification. Authenticated digests and serialized plan approvals belong to external recipe distribution. Planning does not execute project code.

## Recipe catalog ownership

Official recipes live in this repository under `recipes/official/` so schema and engine changes can be tested together. Community recipes live in the separate curated [getporto/recipes](https://github.com/getporto/recipes) repository with its own validation CI and signed release workflow. The CLI consumes bundled official recipes, local files, or verified signed remote bundles without requiring a backend.

## Distribution

GitHub Actions runs Rust checks on Linux, macOS, and Windows. The manual `Release Binaries` workflow builds `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`, and `x86_64-pc-windows-msvc` archives and raw executables, generates `SHA256SUMS` for both, and attaches them to an approved release tag so installers and `self-update` can use them. Root `install.sh` and `install.ps1` resolve the latest stable or pinned release, inspect any existing binary's `--version` to skip a current/newer install, update an older one, or install fresh, verify the matching archive checksum, install without administrator privileges, and are served from `getporto.dev/install` (redirecting to `install.sh` or `install.ps1` by PowerShell user agent) as well as directly from the repository. Crates.io publication remains a separate packaging decision. The documentation site uses Astro + Starlight, builds to static output, and is deployed on Vercel at `getporto.dev` (`getporto-dev.vercel.app` remains the project URL). Neither the CLI nor the site needs an application backend.
