# Source of inertia-rsc-macros

## Overview

The attributes of the crate `inertia-rsc`. Each one takes a function or a type of the app, and writes code that calls
`::inertia_rsc`. `lib.rs` has the macros, `shape.rs` the JSON shape of a type for `#[typescript]`, and `page_query.rs` what
`#[page_query]` makes.

Apps never use this crate by its own name: the code it writes needs `inertia_rsc`. The contract of what it calls is in
the [source of inertia-rsc](../../inertia-rsc/src/EGM.md).

## Interface

| Macro | Options | What it makes |
|---|---|---|
| `#[action]` | none | A constant of type `Action<fn(...) -> ...>`, with the name of the function |
| `#[typescript]` | none | The same type, with `ts_rs::TS` and its JSON shape. An enum with only names is also a value for a prop |
| `#[page_query]` | the path of a route | A `#[laravel::query]` struct that is also `Serialize`, `Default` and `ts_rs::TS`, with the method `href` |
| `#[use_cache]` | `private`, `store = "..."` | An `async fn` that looks in the cache first |
| `#[once_per_request]` | none | A `fn` that returns a future. The work is shared in the request |
| `#[stored_page]` | `paths = function`, `static`, `cdn` | The handler, and its entry in the list of stored pages |
| `#[derive(CacheProps)]` | none | `CacheProps` for a struct with fields of type `Node` |

[lib.rs: `action`, `typescript`, `page_query`, `use_cache`, `once_per_request`, `stored_page`, `cache_props`]

Options can be combined. [lib.rs: `CacheOptions`, `expand_stored`]

## Invariants

- What a macro refuses is a `syn::Error`, which becomes a compile error, and no panic. [lib.rs: `action`, `use_cache`]
- `#[action]` needs an `async fn` with a first argument and a return type, without generics. It does not check the types
  itself. The trait `ActionFn` does that, also for the limit of six arguments. [lib.rs: `expand`]
- `#[use_cache]`, `#[once_per_request]` and `#[stored_page]` refuse a function that is not async, generics, `self`, and an
  argument that is a reference and not `'static`. A reference inside another type is not seen. They keep the function inside, with the name `make`. [lib.rs: `wrap`]
- `#[use_cache]` needs a return type. [lib.rs: `expand_cached`]
- `#[use_cache]` refuses calls that read the request, such as `context::get(...)`. `REQUEST_HELPERS` is the list.
  [lib.rs: `REQUEST_HELPERS`, `refuse_request_helpers`]
  - With `private`, the helpers of the visitor are allowed: `context::{get, all, has}` and `session::{csrf_token, csrf_field}`.
  - The check sees only calls in the function itself, written with the module. An imported `get()` is not seen. The crate
    `inertia-rsc` looks at the result as well.
- `#[stored_page]` refuses arguments of one visitor, by the name of the type, also in an `Option`. An alias is not seen.
  [lib.rs: `OF_A_VISITOR`, `last_name`]
- `#[once_per_request]` makes a `fn` and not an `async fn`: the place of the call decides which values it shares, and not the
  place of the `await`. [lib.rs: `expand_once`]
- `#[page_query]` refuses a struct without named fields, generics, a `#[serde(default)]` above the struct, which would call
  itself, and a field without a fallback: `#[default]`, a default of serde or
  `Option`. So an empty address can always be read, and `Default` is made from one. An `Option` under another name is refused.
  [page_query.rs: `expand`, `has_fallback`]
- A field of it has one name, for Laravel, Rust and TypeScript: `rename(...)`, `rename_all(...)` and `bound(...)` of serde are refused, and
  renaming a field with `#[ts(...)]`. [page_query.rs: `refuse_two_names`]
- The path of `#[page_query]` starts with `/`, and has only parameters such as `{film}` and `{post:slug}`. Each is an argument of `href`, in order.
  [page_query.rs: `parameters`]
- `#[derive(CacheProps)]` refuses enums and unions. The key has all fields, in order. [lib.rs: `cache_props`]

### Shapes

- A shape that is not known for sure is `Any`, and is not compared. An option of serde or ts-rs that `shape.rs` does not know
  gives `Any` too, and no error. [shape.rs: `known`, `Options`]
- Known shapes: a struct with named fields, a struct around one value, and an enum with only plain variants.
  [shape.rs: `known`]
- For `#[typescript]` and `#[page_query]`, a last comma in `#[serde(...)]` is taken away: ts-rs would forget the whole attribute.
  [lib.rs: `without_last_commas`]
- An enum with only names, all known for sure, also gets `Accepts<ts::string>`, with those names as `TEXTS`. One with a skipped variant
  does not: serde cannot write it. The names come from serde's attributes, so an enum with a `Serialize` of its own is sent wrong. [shape.rs: `prop`, `name_of`]
- Shapes are compared six objects deep. Each depth has its own implementation. [shape.rs: `of`]
- All eight cases of `rename_all` follow serde. `rename` wins. [shape.rs: `Case`]

## Side Effects

- The macros read and write no files.
- `#[action]` registers a `Registered`, `#[stored_page]` a `StoredHandler` and `#[page_query]` a `PageQuery`, with `inventory`. So they work
  without a list in the app. [lib.rs: `expand`, `expand_stored`; page_query.rs: `expand`]
- `#[derive(CacheProps)]` also writes `::laravel::Result`, and `#[page_query]` writes `#[::laravel::query]`. So the app needs the crate
  `laravel` under that name. [lib.rs: `cache_props`; page_query.rs: `expand`]

## Verification

- Run: `cargo test -p inertia-rsc-macros`
- The tests of what the macros make are in the other crates: `cargo test -p inertia-rsc`, and
  `cargo test -p inertia-rsc-build` for the shapes.
