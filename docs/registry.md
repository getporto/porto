# Registry Providers and Recipe Registry

Porto supports a committed static recipe index and signed remote recipe bundles over HTTP(S). The official catalog default is the `getporto/porto` GitHub Release asset `https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json`, with the embedded official Ed25519 public key; `getporto.dev` is not required for registry distribution. Porto does not query package metadata registries.

## Native metadata

A **Registry Provider** obtains metadata from Packagist, crates.io, npm Registry, Go module infrastructure, or another native source. Registry and ecosystem qualify a canonical package ID. Porto does not mirror registries, host artifacts, replace native source settings, or resolve dependency graphs. It must not bypass configured private sources or send their identifiers or credentials to public services by default.

[Ferry](https://github.com/PrevailExcel/ferry) is implemented as an optional discovery provider for Laravel Go and Laravel Rust packages and ports, using its public API at `https://ferrypkg.xyz` (or `PORTO_FERRY_URL` for a mirror/tests). Ferry metadata is untrusted third-party evidence: declared parity and inferred lineage are for review and never authorize substituting or installing a package. See [Ferry discovery provider](specification.md#ferry-discovery-provider) for filters, fallback, limits, and output rules.

## Local and bundled catalog

```mermaid
flowchart TD
    P[Porto CLI] --> N[Native package registries]
    P --> L[Local Integration Recipes]
    P --> B[Bundled static index]
    P --> I[Local index file]
    P --> U[Signed remote recipe bundle]
    U --> V[Verify Ed25519 signature and recipe digests]
    V --> C[Verified local cache]
    R[Approved release workflow] --> A[Signed release assets]
```

`recipes/index.json` is committed alongside official recipe JSON files in this repository. Community recipes live in [getporto/recipes](https://github.com/getporto/recipes) with their own catalog, validation CI, and signed release assets. The index is schema version 1 and contains entries sorted by recipe ID. Paths are relative to the recipe catalog root; the SHA-256 digest covers the exact recipe file bytes. Duplicate recipe IDs, invalid schema, unsafe relative paths, and malformed digests are rejected. Multiple recipes may target the same package for different frameworks; each has its own ID and compatibility context.

Search works offline by recipe ID, package, alias, or framework, with optional ecosystem and framework filters:

```sh
porto search tailwind --js
porto search filament --php
porto search serde --rust --framework axum
porto search uuid --go --framework gin
porto search --index path/to/index.json laravel
```

`--index` reads a local metadata index file (a directory containing `index.json` is accepted). It reads metadata only and does not install or execute recipes. If no recipe matches, Porto may query the optional Ferry provider for Laravel Go/Rust ports and alternatives; `--ferry` skips recipes and queries Ferry directly. Use `--ferry` with `--go` or `--rust` (or neither for both); `--ferry` never installs anything.

## Signed remote bundle

Generate the index and the full signed-catalog payload:

```sh
porto recipe index --recipes-dir recipes --output recipes/index.json
porto recipe bundle --recipes-dir recipes --output porto-recipes-registry.json
```

The bundle is schema version 1 JSON containing `id`, `version`, `package`, `aliases`, `framework`, `path`, `sha256`, and the raw `content` of each validated recipe. The bundle is limited to 4 MiB and 1024 entries on download. Every embedded recipe must pass the same schema checks as a local recipe, and its metadata and SHA-256 must match the embedded bytes.

`porto recipe bundle` only builds an unsigned payload. Maintainers sign its exact bytes into a detached hex signature using an Ed25519 key:

```sh
porto recipe keygen --output /path/to/signing-key
# Keep the private key file secret. Store its public key hex in your trusted channel.
porto recipe sign --input porto-recipes-registry.json --output porto-recipes-registry.json.sig --key-file /path/to/signing-key
```

The private key file contains a random 32-byte seed encoded as hex. The `keygen` command prints the corresponding public key as 64 hex characters. Do not commit the private key or pass it as a command-line argument for signing; use a protected file or a CI secret file.

Use the default official GitHub catalog with `--remote` without a value:

```sh
porto search tailwind --remote
porto --path /path/to/project integrate tailwindcss --remote --dry-run
porto search tailwind --remote --offline
```

`--remote` without a URL resolves to `https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json` and uses the embedded official public key. A pinned official URL under `https://github.com/getporto/porto/releases/` also uses the official key by default. Custom sources require an explicit key:

```sh
porto search tailwind --remote https://example.test/releases/download/v1/porto-recipes-registry.json --public-key <64-hex-public-key>
porto --path /path/to/project integrate tailwindcss --remote https://example.test/releases/download/v1/porto-recipes-registry.json --public-key <64-hex-public-key> --dry-run
porto search tailwind --remote <same-url> --public-key <same-key> --offline
```

The CLI downloads the bundle and its `.sig` sibling over HTTP(S), verifies the Ed25519 signature over the exact downloaded bytes, validates the bundle schema, and verifies every embedded recipe's metadata and SHA-256 before using or caching it. A bad signature, wrong key, malformed bundle, mismatched digest, or altered recipe is rejected. A failed online download never falls back automatically to a cache. `--offline` reads only the previously verified cache for that URL and still verifies it against the supplied public key. The bundled and local-index `search` paths remain offline alternatives when `--remote` is omitted.

The cache defaults to `<user cache dir>/porto/recipes`, or `$PORTO_CACHE_DIR/porto/recipes` when set. It stores only bundles that passed verification. Network timeouts are bounded, redirects follow the HTTP client's normal policy, only `http://` and `https://` URLs are accepted, and downloaded responses have strict size limits. A signature proves who published the signed bytes; it does not prove that a recipe is safe or correct, so recipe review and explicit integration approval remain required.

## Distribution and publication

The `Recipes` GitHub Actions workflow builds and tests Porto, validates official recipe files in this repository, checks that `recipes/index.json` is current, runs fixture-based plan validation for all official recipes, and runs a four-family (`js`, `rust`, `go`, `laravel`) apply-smoke matrix with deterministic mock native managers to confirm every recipe applies and re-plans cleanly without network installs or exceeding free-tier limits. Community recipes use equivalent validation and publication workflows in [getporto/recipes](https://github.com/getporto/recipes). The manual `Real Integration` workflow runs disposable real-tool Astro/Tailwind, Laravel/Filament, and Next.js/Dashild integration tests opt-in.

The manual `Publish Recipes` workflow is the approved publication path. A maintainer selects an existing release tag after review and runs it in the `recipes-publish` environment; configure that environment with required reviewers and set the `RECIPES_SIGNING_KEY` secret to the hex private key seed. The workflow checks out the tag, regenerates and verifies the index, validates recipes, builds the unsigned registry bundle, signs it using a temporary protected key file, generates checksum entries, and attaches these assets to the existing release without overwriting the recipe assets:

- `porto-recipes-registry.json` — validated recipes with metadata and embedded content
- `porto-recipes-registry.json.sig` — detached Ed25519 signature over the exact bundle bytes
- `SHA256SUMS` — combined release checksum manifest, including entries for the recipe assets, archives, and raw executables used by `self-update`; later binary publication merges its entries into the same manifest

The workflow never runs on push and does not create releases, tags, or deploy infrastructure. Creating the release tag and triggering publication remain explicit maintainer actions. The official default asset URL and public key are embedded in the CLI for the official repository releases; custom URLs still require `--public-key`.

### Release signing keys

Two separate Ed25519 keys are configured as `RECIPES_SIGNING_KEY` repository secrets, with the corresponding `recipes-publish` environments requiring reviewer approval:

- Official recipes (`getporto/porto`): public key `666cddbd0adf7f0f4231205ec5983286e4800b7355b8613a9a98165ab37726b5` — embedded for the default official GitHub Release URL
- Community recipes (`getporto/recipes`): public key `c9f79a2677b5ca0a2c759898c192cc5c14c9ffd6077948f3828421acc21d3454` — use an explicit `--public-key` with that repository's release URL

The private keys are held outside the repositories as mode-600 seed files and GitHub secrets; maintainers must back them up securely because GitHub secrets cannot be read back. Losing a key prevents signing new bundles with the same identity and requires distributing a new trusted public key.

## Pinning, provenance, and cache

1. Configure a source identity and trust root independently of downloaded content. Bind each recipe to source, immutable revision, digest, and the authenticated index release. A mutable branch URL is not a pin; operators should point `--remote` at immutable release assets and distribute the expected public key through a trusted channel.
2. Verify the detached signature over the exact bundle bytes before parsing, using the trusted public key supplied by the user or build configuration. Then verify the bundle's recipe metadata and SHA-256 digests. A checksum delivered with an untrusted bundle proves neither origin nor freshness.
3. Use the user-local cache partitioned by URL and verify cached bytes against the trusted key again on offline use. Online refreshes use bounded timeouts and never silently fall back to another source. Offline use reports missing or invalid cache entries explicitly.
4. Report source, revision, digest, verification status, and compatibility in previews and outcomes. Trust in a publisher does not waive operation approval. Local files and future third-party sources follow the same schema and execution constraints.

See the [security model](security-model.md) for enforcement requirements.
