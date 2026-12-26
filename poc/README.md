# rust-rsc-jsx (proof of concept)

Compiles JSX inside Rust to [rust-rsc](https://github.com/jnsdnnls/rust-rsc) builder calls,
so React Server Components can be written with JSX and served by Laravel Rust with no
JavaScript runtime on the server.

```
app/pages.rsx --build.rs--> OUT_DIR/pages.rs --rustc--> Laravel Rust binary --> HTML / Flight
```

- `compiler/`: the compiler. No dependencies. Also a CLI: `cargo run -p rust-rsc-jsx-compiler -- file.rsx SearchBox`
- `runtime/`: helpers the generated code calls
- `example/`: Laravel Rust 0.5 app. `cd example && cargo run -- serve`

## What the syntax means

| JSX | Rust |
| --- | --- |
| `<p className="a">hi {name}</p>` | `el("p", ...)` |
| `<Card venue={v} />` | `Card(CardProps { venue: v })` |
| `<FavoriteButton />`, when `components/FavoriteButton.tsx` exists | a React client component |
| `ssrFallback={...}` on a client component | HTML shown until its code loads |
| `<Suspense fallback={...}>{load().await}</Suspense>` | streamed content; captured values must be `'static` |
| `{items.iter().map(\|x\| <li key={x.id}>..</li>)}` | a keyed list |
| `{cond.then(\|\| <p/>)}` | conditional (`cond && <p/>` is not valid Rust) |

Code inside `{ }` is Rust, not JavaScript.

## Checked

- The venues page written in JSX gives the same Flight output as rust-rsc's hand-written
  builders, for three queries (`cargo test`).
- Laravel Rust 0.5.0 serves it as HTML and as streamed Flight.
- JSX syntax errors name the `.rsx` file and line. rustc errors name the generated file,
  usually with the same line number but not the same column.

## Not done

- Not tested in a browser: hydration of this example and its client components
- Server actions (rust-rsc has none either)
- `{...spread}` attributes, and most named HTML entities
- Prop types shared between Rust and TypeScript
- `.rsx` support in rust-analyzer, rustfmt and editors
- `.rsx` files in subfolders
- Laravel has its own `IntoResponse` trait, so handlers convert `RscStream` through Axum's
  (see `example/src/main.rs`)

`example/src/data.rs`, `example/src/handwritten.rs` and `example/components/` are copied from
rust-rsc (MIT OR Apache-2.0).
