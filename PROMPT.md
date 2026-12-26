/egm:egm-brainstorm Turn the proof of concept in ./poc into a usable library: React Server Components for Laravel Rust, written in Rust with JSX.

Read poc/README.md, poc/compiler/src and poc/example first. Run `cargo test` in poc and confirm it passes. Treat poc as evidence, not as the design.

Goal: a Laravel Rust developer adds a crate, writes server components in .rsx files, keeps client components in .tsx, and gets streamed HTML plus Flight navigation with no JavaScript runtime on the server.

Fixed constraints:
- Code inside { } is Rust. We do not compile JavaScript to Rust.
- Client components stay ordinary React, bundled by Vite.
- Output must match rust-rsc's hand-written builders. Keep that test.
- Pin exact versions of rust-rsc, laravel-rust and React: all of these are young and changing.

Challenge these with me, one question at a time:
1. Build-time .rsx compiler or an rsx! proc macro? Weigh editor support, error positions and JSX text.
2. Depend on rust-rsc, fork it, or contribute upstream? It is v0.1 with very few commits.
3. How do server actions work, given that rust-rsc has none? Cover argument validation, authorization, Laravel's CSRF check and untrusted Flight input.
4. How are prop types shared between Rust and TypeScript?
5. How are client components discovered, and what happens when a name is missing?
6. What is the smallest useful v0.1, and what is out of scope?

Success for v0.1: the venues example hydrates in a real browser with no React warnings, client components work, Suspense streams, and a type error points to the .rsx file.

Do not write production code until I approve the reviewed design. After approval, implement in small milestones, each with tests, and stop for my review after each one.
