# rust_rsc: node trees and the Flight writer

## Overview

The tree of a page (`Node`), and the writer that turns it into React's Flight format. The files were copied from the
project rust-rsc, commit `fe9ec90`, version 0.1.0. They have their own licenses, `LICENSE-MIT` and `LICENSE-APACHE`.
The comment at the top of [mod.rs](./mod.rs) lists what is different here. Keep that list true.

The module is public but hidden from the docs. The code that the `.rsx` compiler generates calls it. Apps use only
`Node` and `Props`, which the crate exports again.

## Interface

### Trees

- `Node` is the tree. It is `#[non_exhaustive]`. Its variants are `Empty`, `Text`, `Number`, `Element`, `Fragment`, `List`,
  `Suspense` and `Lazy`. Hidden ones are `Passed` (a place in a cached component) and `Data` (a value that is not markup).
  [node.rs: `Node`]
- Builders: `el`, `client`, `client_with_children`, `client_export`, `suspense`, `lazy`, `list`, `fragment`, `text`.
  [mod.rs: `el`, `client`, `client_with_children`, `client_export`, `suspense`, `lazy`, `list`, `fragment`, `text`]
- `known::{el, client_with_children, text}` are the same for names and texts that are fixed in the markup. They copy no
  text. Generated code uses these. [node.rs: `known`]
- `Node::key` and `Node::fallback` change a node. [node.rs: `key`, `fallback`]
- What can become a node: `IntoNode`, `IntoChildren` (also arrays, `Vec`, and tuples of 2 to 8) and `IntoRenderResult`
  (also a `Result`). [node.rs: `IntoNode`, `IntoChildren`, `IntoRenderResult`]
- The parts of a tree: `Element`, `ElementType`, `ClientReference`, `SuspenseNode`.
  [node.rs: `Element`, `ElementType`, `ClientReference`, `SuspenseNode`]
- `RenderError` has a `message` and a `digest`. It keeps Laravel's own error, if it came from one. [node.rs: `RenderError`]
- `Props`, `Value` and `IntoProps` are what an element is given. A value can be a `Node` or a `Promise`.
  [value.rs: `Props`, `Value`, `IntoProps`]

### Output

- `render` and `render_with` give a stream of bytes, `RscStream`. `render_to_string` and `render_to_string_with` wait for all
  of it. [render.rs: `render`, `render_with`, `RscStream`, `render_to_string`, `render_to_string_with`]
- `RenderOptions` has `dev` and `on_error`, and for this crate only `timed` and `on_client`. [render.rs: `RenderOptions`]
- For this crate only: `failure`, `Lazy`, `LazyFuture`, `LazyState`, `panic_message`.
  [mod.rs: `failure`, `Lazy`, `LazyFuture`, `LazyState`, `panic_message`]
- `Encoder` is the trait between the stream and the format. `FlightEncoder` implements it.
  [render.rs: `Encoder`; flight.rs: `FlightEncoder`]

## Invariants

### Trees

- Props keep their order. A name that is set again keeps its first place. [value.rs: `Props`]
- `insert` removes one `r#` at the start of a name. `named` and `from_entries` do not, and `from_entries` does not look
  for a name that is there twice. [value.rs: `insert`, `named`, `from_entries`]
- A value that serde cannot write becomes `null`, without an error. [value.rs: `json`]
- On an HTML element, a `style` that is a text becomes the object that React needs. On a client component it stays as it is.
  [node.rs: `build_element`]
- `key` and `ref` are not props: `key` is taken out, and `ref` is dropped. [node.rs: `build_element`]
- Each client component is made in a Suspense boundary of its own, with an empty fallback. Its key moves to the boundary.
  [node.rs: `reference`]
- `key` changes only elements and boundaries, and `fallback` only boundaries. Other nodes stay as they are.
  [node.rs: `key`, `fallback`]
- A Laravel error stays a Laravel error. Only one with a server status, and no redirect, gets the message and the
  places as context. [node.rs: `failure`, `to_laravel`]

### Format

- A row is `<number in hex>:<payload>` and a line end. The root is row 0. All other rows share one counter, from 1. Actions are not counted here:
  `crate::render::Writer` adds their rows, from 0x1000000.
  [flight.rs: `alloc`]
- Rows that a model row needs come before it: imports, the symbol of Suspense, start times. [flight.rs: `row`]
- Each client component has one import row, for its name and its export. [flight.rs: `import`]
- An empty boundary of a client component is left out inside a `<Suspense>` of the app. One with a fallback of its own stays.
  [flight.rs: `write_node`]
- `Passed` is written as `null`. So replace it before you write. [flight.rs: `write_node`]
- A lazy node is queued once. Written again, it has the same row number. [flight.rs: `schedule`]
- A promise always has a row of its own, also when its value is there. [flight.rs: `write_value`]
- A text that starts with `$` gets one more `$`. [flight.rs: `write_flight_string`]
- The digest of an error is its own. Else it is what `on_error` returned, else a hash of the message. [flight.rs: `digest`]
- The browser gets the message of an error only with `dev`. [flight.rs: `error_row`]
- `timed` does not look at `dev`. The caller sets it only in development. [flight.rs: `schedule`; render.rs: `timed`]

### Order

- The root comes first. Later rows come when they are ready, in any order. No chunk is empty. [render.rs: `next_chunk`]
- A panic in a lazy part is an error of that row only. [render.rs: `contain_panics`]
- A part that a stored page leaves out writes no row, although its number was sent. [render.rs: `next_chunk`]

## Side Effects

- Writing changes the tree: futures are taken out of it. [flight.rs: `schedule`]
- Nothing runs until the stream is polled. Lazy parts run at the same time, in that poll, and not as tasks.
  [render.rs: `RscStream`]
- `on_error` runs once for each failed row, also when its error has a digest. `on_client` runs each time a client component is
  written. [flight.rs: `digest`, `write_element`]
- Each lazy part runs in `crate::stored::part`, which can leave it out of a stored page. [render.rs: `contain_panics`]
- No files and no network.

## Verification

- Run: `cargo test -p inertia-rsc`
- `cargo test --workspace` also runs `examples/venues`, which compares the output with the original project.
