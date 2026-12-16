# Integration fixtures

Bootstrap detector tests live in [`crates/porto-adapters/src/lib.rs`](../crates/porto-adapters/src/lib.rs). They use disposable directories and cover detection evidence and JavaScript conflicts.

[`add` CLI tests](../crates/porto-cli/tests/add.rs) exercise command previews, explicit selection and ambiguity, and native invocation with a fake executable on Unix.

[`integrate` CLI tests](../crates/porto-cli/tests/integrate.rs) cover the Astro preview, project snapshots before and after planning, deterministic output, existing wiring, incompatible inputs, and linked paths on Unix. [`recipe` CLI tests](../crates/porto-cli/tests/recipe.rs) validate bundled recipes, fixture planning, invalid JSON/schema/steps/control characters, local `--recipe` plans with presentation and additional dependencies, static index generation/freshness, and `search` against bundled and local indexes. [`remote` CLI tests](../crates/porto-cli/tests/remote.rs) use a local HTTP server and generated keys to cover signed bundle fetch, search, remote integration preview, tampered bundle/signature/digest rejection, wrong key rejection, offline cache use, cache corruption, and unsupported URL schemes.

A Linux smoke test used disposable projects under `/tmp/opencode`: `add` installed `is-number` through npm, `itoa` through Cargo, and `golang.org/x/text/language` through Go. `integrate` applied Tailwind CSS 4.3.5 to Astro 5.18.2 with npm; a separate Astro build confirmed the emitted CSS contained the `text-red-500` utility used by its page. The preview, declined approval, and second application left the relevant files unchanged. A real npm failure induced with offline mode and a fresh cache also left the recipe files unchanged.

The version matrix repeats the native npm install, apply, Astro build with emitted utility CSS, and no-op re-run on Astro 5.18.2, 6.4.8, and 7.5.2. Additional npm fixtures verify that `add tailwind@3.3.2` installs `tailwindcss` 3.3.2 and `add tailwind@latest` resolves the current stable npm tag (4.3.5 at the time of the test).

A separate Linux smoke test used PHP 8.4.28, Laravel 13.48.0, Filament 5.12.6, and SQLite in disposable projects under `/tmp/opencode`. `add filament/filament` updated Composer's manifest and lockfile without installing the panel or creating a database. The scripted integration installed the panel, applied pending Laravel migrations, and created a user from stdin. Laravel feature tests returned HTTP 200 for `/admin/login` and for the authenticated `/admin` dashboard, and confirmed the published stylesheet existed. Interactive refusal of all optional steps kept the project unchanged. A duplicate scripted user request was rejected.

Planned tests should include pinned Astro and Laravel fixtures, golden Integration Plan previews, compatible and incompatible versions, conflicting and already-integrated projects, stale inputs, failures at individual steps, and idempotent reruns. Test path and process behavior on Linux, macOS, and Windows before advertising support.

Use mock executables to capture argv, environment policy, and working directory without contacting registries. Run real manager checks only as opt-in jobs against temporary copies. Never mutate a developer's real project or use real secrets. Keep native manifests and lockfiles generated through their respective native managers.
