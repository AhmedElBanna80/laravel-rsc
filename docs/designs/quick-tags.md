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

What still waits: new, changed or reordered Rust code in braces, a client or server component and its props, a new `<Suspense>` or `<Head>`, and all Rust around the markup.

**A release build stays as it is**, to the letter: its code does not go through any of this.

## How

Each largest piece of markup becomes a template and its holes. A hole is what only Rust can make: one for each dynamic attribute, each `{...spread}`, each
child in braces, and each component. They are in the order of the file. Nothing here is code for a release build:

```rust
// <p className="card" title={hint}><b>Price</b> {price}<Buy id={7} /></p>
quick_markup("venues 5f3a…", 0, "[\"p\",[[\"className\",\"card\"],0],[[\"b\",[],[…]],1,2]]", [
    Hole::props(Props::new().named("title", hint)),
    Hole::node(child!(price)),
    Hole::node(/* the code for <Buy>, as today */),
])
```

- **Attributes are a list in the order of the file**, plain ones and holes mixed: with `{...rest}` the later one wins.
- **The hash** is of the code without the templates. Comments and white space between words count as one space, and texts in Rust code stay as they
  are. So markup can be put around a `{…}` of several lines. What is written for `check_links!`, which has line numbers, is left out of it. The same hash means: the same
  holes, in the same order, with the same code.
- **Markup in a hole**, such as `{items.iter().map(|i| <li>{i}</li>)}`, is a template of its own. Its number is its place in the code.
- **A component on its own**, such as `|i| <Card item={i} />`, is a template that is only a hole. So a tag can be put around it.
- **Children of a component** are a template too, one that gives a list and not one node: `<Badge>New</Badge>` must send a text, and not a list with a text.
- **The holes stay inside the call**, in an array. What they borrow lives as long as in a release build.
- **The running app** parses a template once, and builds its nodes with the same functions as a release build, which also look at `key`, `ref` and `style`.
- **A text or a plain attribute** is part of a template, also when it is written as `{"…"}`. All texts of a Markdown file are. `quick` and `quick_text` go.
- **Mistakes** in the markup are found by the same compiler, before a template is given to the app. Then nothing is given, and the build shows the error.
- **Vite** stays as it is: `markup.json` has templates instead of texts, by module and number.

## What still waits for the build, in the README

Rust code, components and their props, the first child of a component that had none and the removal of its only one, anything around or beside a `{…}` or component
that is alone in a `<Suspense>`, headings and links in Markdown, and anything outside markup.

A tag around a client component makes a new one of it, so it loses its state, as it does after a build today. Until the build is done, an error when a page is drawn
names the old line.

## What could go wrong

1. Debug and release draw differently. Against it: both must draw `tests/after.txt` of the fixture, which a release build has written, and the
   examples' browser checks run both ways.
2. A new template is put into the holes of another file. Against it: a test with pairs of sources. Where the hash is the same, the old holes with the new template
   must render what a release build of the new source renders; where it must not be the same, it is not.
3. The debug build or a debug page gets slower. To measure: the build of the largest example, and a page with 1000 rows, before and after.

## The experiment, and when to stop

First the compiler and the runtime function, without Vite, and the pairs of sources. Go on if all tests pass in a debug build, the build of the largest example gets less
than 10 % slower, and a debug page with 1000 rows is at most twice as slow. Otherwise it is not built, and this file says why.

Then the issue's own criteria: in less than a second on screen, with a browser check that fails without this; the README says what still waits; and the code for a release
build is the same as before, compared file by file.

### Its result

It is built. On a Mac, debug build, the median of 60 pages and of 5 builds:

| | Before | With templates |
| --- | --- | --- |
| A page with 1000 rows | 6.3 ms | 8.1 ms |
| Build of the movie app after a change to `pages.rsx` | 1.56 s | 1.56 s |
| Build of the venue app | 1.39 s | 1.38 s |

In the browser check of the movie app, a new tag was on screen after 288 ms, and one around Rust code after 141 ms. With `INERTIA_RSC_QUICK=false` the
compiler wrote the same files for all examples as before the change.
