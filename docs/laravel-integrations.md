# Laravel integration reservations

These entries track the built-in PHP integration and future ecosystem reservations. The Go and Rust entries are not executable recipes, package aliases, or promises of API parity.

| Reserved scope | Native identity | Work required before implementation |
|---|---|---|
| Laravel for PHP | [`laravel/framework`](https://packagist.org/packages/laravel/framework), Composer | Detect an existing Laravel application and its PHP and Laravel versions; distinguish full applications from libraries that use Illuminate components. |
| Filament for Laravel PHP | [`filament/filament`](https://packagist.org/packages/filament/filament), Composer | Implemented for Filament 5 on supported Laravel releases. [Preview or apply the recipe](specification.md#implemented-filament-integration); panel installation, migrations, and user creation each require explicit approval. |
| Laravel for Rust | [`laravel-rust`](https://crates.io/crates/laravel-rust), Cargo | Detect a framework dependency and application context in an existing Cargo project. Validate the framework and toolchain against pinned fixtures. |
| Laravel for Go | [`go.laravel.com`](https://pkg.go.dev/go.laravel.com), Go Modules | Detect a framework dependency and application context in an existing Go module. Validate the framework and toolchain against pinned fixtures. |
| Filament-style admin for Laravel Rust | [`halogen`](https://crates.io/crates/halogen) and companion `halogen-react`, Cargo | Pin a compatible Halogen/Laravel release and prototype panel and renderer registration in a disposable application. See [Ferry's listing](https://ferrypkg.xyz/packages/rust/halogenhq/halogen) and the [upstream quick start](https://github.com/halogenhq/halogen#rust). |
| Filament-style admin for Laravel Go | [`github.com/qalainau/asaka`](https://pkg.go.dev/github.com/qalainau/asaka), Go Modules | Pin a compatible Laravel/Asaka release, verify panel mounting and its database and frontend requirements. Compare with [`halogenhq.dev/halogen`](https://github.com/halogenhq/halogen#go) and [Tungsten](https://github.com/florinp/tungsten) before selecting a default. |

## What Ferry establishes

Checked on **2026-12-16**. `ferry.xyz` is a parked domain; the Laravel package directory is [ferrypkg.xyz](https://ferrypkg.xyz). [Ferry's Filament entry](https://ferrypkg.xyz/php/filament/filament) lists no direct port for Laravel Go or Laravel Rust. The [Go package entry](https://ferrypkg.xyz/packages/go/qalainau/asaka) spells the project **Asaka**, not **Osaka**, and identifies it as built for Laravel Go. [Ferry's admin panel index](https://ferrypkg.xyz/packages?category=admin-panels) also lists Halogen for both runtimes. Halogen's native identities above come from upstream installation instructions, since the Ferry entries describe its associated skills.

Asaka, Halogen, and Tungsten are independent projects. None should be silently installed in response to `porto add filament` or `porto integrate filament` in a Rust or Go project. Require a deliberate choice of implementation, verify compatibility against that project's upstream documentation, and keep source identity visible in the plan.
