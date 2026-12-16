# Vision and mission

**All packages. One port.**

**Vision:** Make integrating software dependencies as straightforward as installing them, regardless of programming language, framework, or package ecosystem.

**Mission:** Reduce the repetitive work required to install, configure, connect, and validate third-party dependencies in existing projects.

## The gap between installed and ready

Installing a package may leave companion dependencies missing, middleware or service providers unregistered, or the application with no configuration. Developers must find compatible versions, generate boilerplate and environment templates, initialize the package, and verify that it works. Porto proposes versioned, inspectable Integration Recipes for that work.

Porto's original direction was one interface to native package managers. That remains useful infrastructure. The product now centers on framework-aware integration, including compatibility checks, change previews, and Verification. See the [competitive analysis](competitive-analysis.md) for what existing tools already do.

## Product principles

- Be language-agnostic, framework-aware, and package-manager-agnostic. Work with existing projects across platforms; validate claimed support with fixtures.
- Keep native package managers authoritative. Native manifests and lockfiles remain the source of truth. Basic commands require no Porto-specific project manifest.
- Make Integration Recipes the primary product investment. Favor explicit operations, inspectable and reproducible changes, and security by design.
- Keep interfaces small enough for community-contributed integrations and deployment simple enough for local use. Require no account, telemetry, or remote backend.
- Avoid vendor lock-in: leave ordinary project configuration and native dependency metadata behind so teams can maintain the result without Porto.

## Non-goals

Porto will not replace Composer, Cargo, npm, Go Modules, or other native managers; implement a new dependency resolver; replace native manifests and lockfiles; or become a programming framework, package host, runtime version manager, OS package manager, container orchestrator, mandatory cloud service, AI-dependent tool, or unrestricted remote script engine.

## What would validate this direction?

Show that the same Integration Plan model can integrate a real dependency into an existing JavaScript project and a PHP project. Compare with the official installers on customized fixtures. The meaningful outcomes are fewer manual steps, understandable diffs, verified results, safe refusal, and actionable recovery after failure. Measure these in tests and observed trials without mandatory telemetry.
