# PROTOTYPE: checking client component props from `.rsx`

Throwaway code. It answers one question and is not the design. Nothing here is
production code, and `compiler/` is a modified copy of `poc/compiler`.

## The question

A client component declares its props in its `.tsx` file. Can the build reject an
`.rsx` file that passes the wrong props to it (wrong name, missing prop, wrong type,
something that cannot be sent to the browser), and point at the right line?

## Answer (2026-12-25)

Yes for names, missing props, basic types, lists, objects and functions: 20 of 20
checks pass. Not for everything TypeScript can express; see "Problems found".

## Second experiment: passing an existing Rust struct (2026-12-26)

Question: can the `.rsx` compiler write the field-by-field copy itself, so the developer
passes a struct they already have and every field is still checked?

Answer: yes. 25 of 25 checks pass (the 20 above and 5 new wrong pages), and a second
test confirms the output. What it shows:

- `<VenueMap venue={venue} />` works with an ordinary Rust struct. The struct does not
  need to be serializable or to carry any annotation.
- Nested objects, lists of objects (`Vec`, slice, array), and optional or nullable
  objects (as an `Option`) all work.
- Only the fields the `.tsx` file declares are read. The test passes structs holding an
  owner email, a door code and an internal cost, and none of them reaches the output.
- A TypeScript field `postalCode` is read from the Rust field `postal_code`.
- A missing field, a wrong field type, a wrong type in a nested object and a wrong type
  in a list item are each rejected on the right line. The snippet names the object and
  the field, for example `client::field::VenueSummary::id(...)`.
- The hand-written form `client::VenueSummary { ... }` still works, for the case where
  the Rust struct does not have the fields the component wants.

Costs found:

- The error snippet shows generated code the developer did not write, and the column is
  far off (column 252 to 1361). The generated line for one `<VenueCard>` is 2,248
  characters; the Rust compiler trims it around the mistake.
- An optional or nullable object must be passed as an `Option`. A plain struct is
  rejected with "an object prop that may be absent must be passed as an `Option`".
  (Optional texts and numbers still take the plain value.)
- Every copied field is cloned, so each field type must be `Clone`.
- A field must be a real field with the expected name. A value computed by a method, or
  a field named differently, needs the hand-written form.
- A list must have an `.iter()` method; an iterator chain must be collected first.

Not tested: private fields in another module, `Rc`/`Arc`/`Box` around a struct, a field
name that is a Rust keyword, and `HashMap` values.

## Run it

```sh
./prototype.sh             # read the .tsx props, build the correct page, try every wrong one
./prototype.sh --verbose   # also print each full error message
```

Needs Rust 1.99.1 (pinned in `rust-toolchain.toml`) and Node 22 or later.

## How it works

1. **`tools/extract-props.mjs`** reads every `components/*.tsx` with the TypeScript
   compiler (TypeScript 7.1.2, the `typescript/sync` API) and writes `client-props.json`:
   each component's props, whether each is optional, and its type in a small vocabulary
   (text, number, boolean, list, null, object, fixed set of texts, React node, any,
   "cannot be sent"). It also stores a hash of every file it read. It takes 50 to 220 ms.
2. **The `.rsx` compiler** (`compiler/`, run from `example/build.rs`) reads that file.
   It first recomputes the hashes and stops if a `.tsx` file changed, is new, or is gone.
3. **Checked by the `.rsx` compiler itself**, so the message names the `.rsx` file, line
   and column: unknown prop, missing required prop, a function prop, children given to
   a component that takes none, and a text outside a fixed set (`tone="danger"`).
4. **Checked by the Rust compiler**: types. Each value is wrapped in a call such as
   `Prop::<ts::string>::required(value)`, which only compiles for a Rust type that the
   TypeScript type accepts (`runtime/src/lib.rs`). The error is reported on the value,
   at the right line, in the generated file.
5. **Objects** are copied field by field by generated code (second experiment). Any
   Rust value with the right fields can be passed: an existing struct, or
   `client::VenueSummary { id: ..., name: ..., tags: ... }` written by hand. Each field
   goes through its own generated checking function.
6. **Optional and nullable props** take the plain value or an `Option` of it.

## What the checks show

- The correct page (`example/app/pages.rsx`) builds, and a test finds every value in
  the output as written (`cargo test`).
- 21 wrong pages (`example/cases/*/pages.rsx`, one mistake each, on line 6) are all
  rejected with a message naming the problem and line 6. Seven are caught by the `.rsx`
  compiler and 14 by the Rust compiler.
- A changed component file, a changed imported type file and a new component file are
  each noticed, with the message "client-props.json is out of date: ... Run `npm run props`".
- The check can fail: before a fix, the Rust compiler reported type errors on line 5
  instead of line 6, and the runner marked those cases as failed.

A probe with less tidy components (not kept in the repo) showed: `React.FC` and
`memo(...)` components are read correctly, and a TypeScript `enum` of texts becomes a
fixed set of texts.

## Problems found

- **The column is wrong and Rust errors name the generated file.** Example:
  `out/pages.rs:6:173` for a mistake at line 6, column 31 of the `.rsx` file.
- **Objects had to be rebuilt by hand** in the first experiment. The second experiment
  removes this for structs whose fields match. A component that spreads HTML button
  props still has 291 props and a `style` object with hundreds of optional fields; a
  Rust struct would need every one of those fields, which is unusable.
- **Some types are accepted without a check.** `any`, `unknown`, `string | number`,
  `Record<string, number>` and `1 | 2 | 3` all accept any serializable value. A fixed set
  of texts is only checked when the `.rsx` file writes the text directly; a Rust
  expression there only has to be text.
- **Some types are not understood.** A generic component (`<T extends string>`) and a
  tuple (`[number, string]`) are reported as "cannot be sent".
- **Any Rust number is accepted for `number`.** Whole or decimal is not checked, and a
  `u64` above 2^53 loses precision in JavaScript.
- **Node must run before Rust.** A fresh checkout has no `client-props.json`, so the
  Rust build stops until `npm run props` has run. Nothing reruns it when a `.tsx` file
  changes; a Vite plugin would have to. Running it from `build.rs` instead is possible,
  since it is fast, and would remove this problem at the cost of Rust builds needing Node.
- **TypeScript 7 only.** Its programming interface differs from TypeScript 5 and 6.
  An app on an older TypeScript would need a second version of the reader.
- **The compiler copy now depends on `serde_json`.** The original has no dependencies.
- **Rust's messages are long**, about 25 lines each, and show type names such as
  `rsc_props::ts::string`. The first line is clear.

## Not tested

The props reaching a real component in a browser (this prototype stops at the output
text), `.jsx` files, components that are not the default export, two different object
shapes with the same name, editor behaviour, many components at once, and Windows paths.
