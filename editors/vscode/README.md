# RSX for Laravel Rust

For the `.rsx` files of inertia-rsc: colours, closing tags, the compiler's errors at their place,
the props of a component while you type, a jump from a component to its file, and formatting.

It starts the language server that is in the `inertia-rsc` package of your app, so `node` must be in the `PATH`. It builds
the app with `cargo build` when you open or save a file. Set `rsx.build` if yours needs another command.

For the Rust between the markup it starts a rust-analyzer: that of the Rust extension, or the one in the `PATH`. It needs
memory for the whole app, 2 GB for a small one. Turn it off with `rsx.rustAnalyzer.enable`.

It is not in the Marketplace yet. To install it:

```sh
cd editors/vscode && npm install && npm run package
code --install-extension inertia-rsc-1.21.0.vsix
```

`npm test` checks the colours, and then the rest in a VS Code that it downloads (1 GB, in `.vscode-test`).
