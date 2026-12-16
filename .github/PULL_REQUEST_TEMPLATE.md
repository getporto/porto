## Summary

Describe the change and link the relevant issue or integration request.

## Type of change

- [ ] Recipe contribution or update
- [ ] CLI, adapter, recipe engine, or documentation change
- [ ] Tests or CI

## Validation

List the commands you ran and their results.

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

For website content changes, include `pnpm install --frozen-lockfile` and `pnpm build` results.

## Recipe submissions

Complete this section when adding or changing a file under `recipes/`:

- Recipe ID and version:
- Recipe file path:
- Fixture or disposable project used:
- `porto recipe validate <recipe.json>` result:
- `--fixture` validation result, if applicable:
- Tested with `integrate --recipe` (preview or approved apply) on:
- Upstream documentation and tested framework/runtime/manager versions:
- Compatibility boundaries and any unsupported configurations:

- [ ] The recipe uses only documented schema v1 fields and supported engine steps.
- [ ] I ran `porto recipe index --recipes-dir recipes --output recipes/index.json` when the recipe directory changed and committed the index update.
- [ ] I updated the recipe version if changing an existing recipe revision.
- [ ] Presentation fields contain printable ASCII only where used and no terminal control sequences.
- [ ] I tested the change on a disposable fixture and removed secrets and private project details.
- [ ] I did not modify third-party documentation, generated files, or Git history.
- [ ] I understand that maintainers review and approve contributions and publication is separate.

## Risks and follow-up

Note compatibility risks, native-manager side effects, documentation updates, and remaining work.
