# A new tag is on screen at once, while you develop

For issue 82. An addition to what a changed text does since 1.22.

## Today

In a debug build, `inertia-rsc-build` gives each text and each plain attribute of an `.rsx` file a number, and writes `quick_text(module, number, "…")`
instead of the text. The name of the module has a hash of its code without the texts. When a file is saved, Vite runs the app's compiled `build.rs`, without
cargo. If the hash is the one of the running app, only texts differ. Vite writes them into a file that the app reads, and the page has them in 0.1 to 0.4
seconds. The build follows as always, and takes about 4 seconds. A new tag changes the hash, so it waits for the build.

## Goal

In a debug build, these are on the page in less than a second, as texts are:

- a new tag without Rust code in it, and a tag that is removed
- a tag put around others, also around Rust code, such as `<div className="card">` around `{price}`
- another name of a tag, and new, changed or removed plain attributes
- tags without code that move, also past code

What still waits: new, changed or reordered Rust code in braces, a client or server component and its props, `<Suspense>`, `<Head>`, and all Rust around the markup.

**A release build stays as it is**, to the letter: its code does not go through any of this.

## How

Each largest piece of markup that is HTML, a fragment or text becomes a template and its holes. A hole is what only Rust can make, in the order of the file:

```rust
// <section className="card"><h2>Price</h2><p title={hint}>{price}</p><Buy id={7} /></section>
quick_markup("venues 5f3a…", 0, r#"["section",{"className":"card"},[["h2",{},["Price"]],["p",[0],[1]],2]]"#, [
    hole::props(Props::new().named("title", hint)),
    hole::node(child!(price)),
    hole::node(/* the code for <Buy>, as today */),
])
```

(The form of the template is only an example here.)

- **The hash** is of the code without the templates, and without line breaks between tokens, because a new tag moves what is below it. So the same hash
  means: the same holes, in the same order, with the same code.
- **Markup in a hole**, such as `{items.iter().map(|i| <li>{i}</li>)}`, is a template of its own. Its number is its place in the code, which is part of the hash.
- **The running app** parses a template once for each version, and puts the holes in. Each hole is used exactly once: the compiler makes it so. If the file has
  something else, the app uses the template that it was built with.
- **A text** is no longer a thing of its own: it is part of a template. So `quick_text` goes. `quick` stays for plain attributes of client components? No: these are
  checked against the types of the component, and wait for the build, as now.
- **Mistakes** in the markup are found by the same compiler, before a template is given to the app. Then nothing is given, and the build shows the error.
- **Vite** changes little: `texts.json` has templates instead of texts, by module and number.

## What could go wrong

1. Debug and release draw differently. Against it: the unit tests of the emitter's output render each piece in both ways and compare, and the examples' browser checks
   run in development and in production.
2. The order in which Rust code runs, or what it borrows, is another one than in a release build. Holes run in the order of the file, as today.
3. Compile errors point to a wrong line. Each hole starts on its own line, as today.
4. The debug build or a debug page gets slower. To measure: the build of the largest example, and a page with 1000 rows, before and after.

## The experiment, and when to stop

First only `emit.rs` and the runtime function, without Vite. Go on if: all tests of the emitter and the library pass in a debug build; the build gets less than 10 % slower;
a page with 1000 rows is at most twice as slow in a debug build. Otherwise this file says why not, and a smaller form is tried: only runs of tags without any code
between two holes.
