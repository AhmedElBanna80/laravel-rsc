# Publishing

Everything is built and tested. `tests/fresh-app/run.sh` packs the crates and the npm
package, installs them in a new app outside this repository, and checks it in a browser.
These steps are left to the author, because they cannot be undone or are a choice.

1. **The licence is chosen: MIT.** The text is in `LICENSE`, and again in each crate's
   folder, because only what is in there is packed. The copied files of rust-rsc are under
   MIT OR Apache-2.0, so MIT covers them too; their notices stay with them:
   `crates/inertia-rsc/src/rust_rsc/LICENSE-*` and `js/LICENSE-rust-rsc`.
2. **Name the public repository** in `repository` in `Cargo.toml`
   (`[workspace.package]`, and `repository.workspace = true` in the three crates) and in
   `package.json`.
3. **Check that the names are free:** `inertia-rsc`, `inertia-rsc-build` and
   `inertia-rsc-macros` on crates.io, `inertia-rsc` on npm.
4. **Decide on the condition** from the design: first an app outside this repository that
   uses the library.
5. **Allow it:** `publish = true` in `[workspace.package]`, and remove `"private": true`
   from `package.json`.
6. **What must an app change by hand?** It is in `CHANGES` in `js/src/upgrade.ts`, which `npx inertia-rsc upgrade` tells.
7. **Run everything once more:** `cargo test --workspace`, `npm test`,
   `examples/venues/run.sh` in both modes, `tests/fresh-app/run.sh`, `tests/starter/run.sh`, and `tests/registry/run.sh`, which installs and upgrades with the
   commands of the README, from a registry on your computer. Then commit and tag:
   cargo does not publish changes that are not committed.
   A pushed tag `v1.25.0` makes a release on GitHub with the crates, the npm package and the editor's extension as files
   (`.github/workflows/release.yml`). It publishes nothing. The tag must be the version in `Cargo.toml`, `package.json` and
   `editors/vscode/package.json` (the test of `editors/zed` compares its own), on a commit of `master` for which `Tests` has passed on GitHub. They
   start with each merge: wait for them, then push the tag. If it was too early, run the release again.
8. **Publish:** `cargo publish -p inertia-rsc-macros -p inertia-rsc-build -p inertia-rsc`,
   then `npm publish`. A version can be withdrawn afterwards, not replaced.
