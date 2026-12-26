# Publishing 1.0

Everything is built and tested. `tests/fresh-app/run.sh` packs the crates and the npm
package, installs them in a new app outside this repository, and checks it in a browser.
These steps are left to the author, because they cannot be undone or are a choice.

1. **Choose the licence.** Put it in `license` in `Cargo.toml` (`[workspace.package]`, and
   `license.workspace = true` in the three crates) and in `package.json`, and add its text,
   in each crate's folder too: only what is in there is packed. crates.io refuses a crate
   without a licence. If it is another one than MIT OR Apache-2.0, the field of `inertia-rsc`
   must name both, such as `BSD-3-Clause AND (MIT OR Apache-2.0)`. The files from rust-rsc keep their own, MIT OR
   Apache-2.0: `crates/inertia-rsc/src/rust_rsc/LICENSE-*` and `js/LICENSE-rust-rsc`.
2. **Create the public repository**, and name it in `repository` in the same places.
3. **Check that the names are free:** `inertia-rsc`, `inertia-rsc-build` and
   `inertia-rsc-macros` on crates.io, `inertia-rsc` on npm.
4. **Decide on the condition** from the design: first an app outside this repository that
   uses the library.
5. **Allow it:** `publish = true` in `[workspace.package]`, and remove `"private": true`
   from `package.json`.
6. **Run everything once more:** `cargo test --workspace`, `npm test`,
   `examples/venues/run.sh` in both modes, `tests/fresh-app/run.sh`. Then commit and tag:
   cargo does not publish changes that are not committed.
7. **Publish:** `cargo publish -p inertia-rsc-macros -p inertia-rsc-build -p inertia-rsc`,
   then `npm publish`. A version can be withdrawn afterwards, not replaced.
