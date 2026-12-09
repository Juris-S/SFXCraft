# Contributing to SFXCraft

## Found a bug

Open a [problem report](https://github.com/Juris-S/SFXCraft/issues/new/choose) and fill in the form.

**Have a fix?** Open the pull request together with the report, with `Closes #` and the issue number. No need to wait for a yes.

## Anything else

Claim an issue by commenting on it before you build, so two people do not do the same work. For a new idea, open a feature request first.

## Pull requests

1. Branch off `main` as `feature/...`, `bugfix/...`, `refactor/...` or `documentation/...`.
2. Before pushing, run:
   ```
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo check --target wasm32-unknown-unknown
   ```
3. Use existing UI tokens (`UiTokens` colours, `RADIUS`, `FONT_*`). No hard-coded colours, radii or font sizes.
4. Sign the [CLA](CLA.md) once by commenting on your pull request.

## Security

Report vulnerabilities privately. See [SECURITY.md](SECURITY.md).
