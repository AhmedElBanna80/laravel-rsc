# Source of inertia-rsc-build

## Overview

Turns `.rsx` files (Rust with JSX) and `.mdx` files into Rust, in the build script of an app. It also checks what the markup
passes to client components, with the types from `client-props.json`.

The steps for one file:

1. `mdx.rs` turns an `.mdx` file into `.rsx`. `highlight.rs` gives its code blocks colours.
2. `parse.rs` splits the source into pieces of Rust and JSX.
3. `emit.rs` writes Rust for each piece, and checks the props with `manifest.rs`. `suggest.rs` finds typing mistakes in tags.
4. `names.rs` warns about markup that keeps people from using the page.

`lib.rs` finds the files and writes the results. The app includes them with `inertia_rsc::rsx_mod!`.

## Interface

### Public

- `Compiler` is what a build script uses. [lib.rs: `Compiler`]
  - `new(folder)` takes the folder with the sources.
  - `client_dir` names the folder of the client components. A second call panics.
  - `mdx_components`, `mdx_heading_ids`, `mdx_highlight` and `mdx_links` are options for `.mdx` files.
  - `run` writes to `OUT_DIR`. `run_or_exit` prints the error and ends with code 1.
  - [lib.rs: `new`, `client_dir`, `mdx_components`, `mdx_heading_ids`, `mdx_highlight`, `mdx_links`, `run`, `run_or_exit`]
- `headings` gives the headings of a Markdown text, as `Heading`. [lib.rs: `headings`, `Heading`]
- Public for tests only, and hidden: `compile`, `warnings`, `Error`, `Manifest`, `Compiler::run_to`.
  [lib.rs: `compile`, `warnings`, `Error`, `Manifest`, `run_to`]

### In this crate

- `Parser::file` gives the `Piece`s. [parse.rs: `Parser`, `file`, `Piece`, `Element`, `Attr`, `AttrValue`, `Child`]
- `Emitter::file` writes normal code. `Emitter::quick_file` writes code for a debug build, as `Quick`.
  [emit.rs: `Emitter`, `file`, `quick_file`, `Quick`]
  - `template` writes a call with the template of a piece of markup, as JSON, and its holes: what only Rust can make. `drawn` makes the
    JSON, and `hole` the code. `{"…"}` is a text there, because the texts of a Markdown file are written so. `crates/inertia-rsc/src/quick_markup.rs` draws it. [emit.rs: `template`, `drawn`, `hole`, `only_text`]
- `Manifest::parse` and `Manifest::stale` read `client-props.json` and compare it with the files. `built_in` has the props of `Link`,
  `Head`, `Form`, `Image`, `Slot` and `Script`. [manifest.rs: `Manifest`, `parse`, `stale`, `built_in`]
- `to_rsx` translates an `.mdx` file, with the options in `Wishes`. [mdx.rs: `to_rsx`, `Wishes`]
- `pieces` and `html` colour code. [highlight.rs: `pieces`, `html`]
- `warnings` finds pictures, buttons, links and fields without a name. [names.rs: `warnings`]
- `tag` and `is_defined` look for names in a file. [suggest.rs: `tag`, `is_defined`]

## Invariants

### Files

- Sources are `.rsx` and `.mdx`, in the folder and the folders in it. Names that start with `.` are skipped, and so are folders
  that start with `_`. [lib.rs: `files`]
- Each part of the path must be the name of a Rust module. An `.rsx` and an `.mdx` file cannot have the same name.
  [lib.rs: `is_identifier`, `run_to`]
- A `.tsx` or `.jsx` file is a component only if its name starts with a capital and has only ASCII letters, digits and `_`.
  `js/src/props/reader.ts` must find the same components. [lib.rs: `is_component`]
- Without `client_dir` the folder is `resources/js/components`, if there are components in it. [lib.rs: `run_to`]
- `client-props.json` is next to that folder. The build stops when it is missing, or not made from the files as they are now.
  [lib.rs: `client_components`; manifest.rs: `stale`]
- A syntax error has the form `path:line:column: message`. Lines and columns start at 1. [lib.rs: `Error`, `run_to`]

### Syntax

- `<` starts JSX only where an expression can start, and only before a name or `>`. [parse.rs: `rust`, `jsx_ahead`]
- The Rust is not parsed, only split into tokens: strings, comments and braces. [parse.rs: `rust`]
- Each piece of Rust stays on its line, so rustc's errors name the right line. Only `key` and `ssrFallback` can come later, after the
  content. Columns are not kept. [emit.rs: `pieces`]
- Lines of text are joined with one space, and empty lines are dropped. Spaces in a line stay. [parse.rs: `collapse`]
- A `}` or a lone `<` in text, an unknown entity, and a name that is set twice are errors.
  [parse.rs: `children`, `entities`, `element`]

### Debug builds

- The name of a module has a hash of its code without the templates. The same hash must mean: the same holes, in the same order, with the
  same code. Otherwise a running app puts a value into the wrong place. [emit.rs: `quick_file`]
- Both builds must draw the same. What is checked or read in one way for a release build is so in a template. [emit.rs: `check_html`, `drawn_element`]

### Tags

- This is the order in which a tag is read. Do not change it: a component of the app replaces a built-in one.
  1. fragment
  2. `Suspense`
  3. client component of the app
  4. built-in component, unless the file has a function with that name
  5. server component: the name, or its last part, starts with a capital
  6. HTML

  [emit.rs: `element`, `client`]
- `Suspense` takes only `fallback` and `key`. `.await` works in its children. A `Result` works only when one `{...}` is the
  only child.
  [emit.rs: `element`]
- A server component `Card` is called with `CardProps`. Its content is the field `children`. Without content, and without attributes
  other than `key`, it is called without arguments. [emit.rs: `server_component`, `props_of`]
- `{...value}` on an HTML tag can be anywhere. On a server component it must be the first attribute. On a client component it is refused.
  [parse.rs: `spread`; emit.rs: `client_component`]
- `<title>` must be in a `<Head>` or an SVG picture. `<Image>` needs `fill`, or `width` and `height`.
  [emit.rs: `check_html`, `client_component`]
- `dangerouslySetInnerHTML` takes the HTML itself, and no object. The element can then have no content. [emit.rs: `raw_html`]
- The built-in `<Head>` takes only `<title>`, `<meta>` and `<link>` as tags. [emit.rs: `only_tags_of_a_head`]

### Props of client components

- Refused: an unknown prop, a missing one, a type that is not supported, and a text in the markup that is not one of those
  allowed. A text from `{...}` is looked at when the page is made, in debug builds only. [emit.rs: `check`]
- Other types are checked by rustc: the generated code calls `inertia_rsc::props`. [emit.rs: `checked_value`; manifest.rs: `convert`]
- An object is copied field by field. So only the fields that the `.tsx` file names reach the browser. [manifest.rs: `copy`]
- A component with `unchecked` is not checked. The build gives a warning, and any value compiles that Rust would take with a check, or
  nearly: a prop that is a promise needs a future, and a field in parentheses is moved. Variables, fields and indexes are borrowed,
  except for a prop that takes elements. What has fields is not sent, unless the app made it JSON itself, or serde writes it without them,
  as with `transparent`: that page, or the part that waits for it, stops. So does an element in a variable, for a prop that is not
  known to take one. [emit.rs: `client_component`, `unchecked_value`, `may_be_borrowed`; lib.rs: `client_components`]
- The objects that an action takes and returns are compared in a constant, for the first six arguments. [manifest.rs: `marker`, `declarations`]
- So are the names of an enum with the texts that a prop, or a field of its object, allows. Of an enum that is itself the value of a
  promise, or in a list there, only the running app checks it.
  [manifest.rs: `knows`, `objects`; emit.rs: `checked_value`]

### Warnings about markup

- Only what is sure gets one. An expression, a spread, a component or an element of one's own can bring a name, so they silence it, and so
  does an app's component around it, or one that gets it in a prop. Not for a picture: nothing around it can give it a text. Taken for granted: that
  markup in a variable or a function is not put into a `<label>`, or a component that names it, somewhere else.
  [names.rs: `may_say`, `may_have`, `Around`]
- What is hidden, with all that is in it, gets none, and neither does a tag that Markdown made: nobody wrote it, and its line is not certain.
  [names.rs: `is_hidden`, `warnings`]
- A field gets one only inside an element that no `<label>` can have in it, because the label can be in another file. An `id` silences it
  too, as it does for a button. An `<input>` of the type `button` or `image` has its name in an attribute, so it gets one outside such an element too. [names.rs: `field`, `NEVER_IN_A_LABEL`]
- `allow-unnamed:` with a reason, on the line of the tag, or alone on the one above, silences it. The lines are those of the file as it is
  written, also of an `.mdx` file. [names.rs: `ALLOWED`, `reason`]
- They never stop a build. [lib.rs: `run_to`]

### MDX

- Front matter starts with `---` on the first line. Its lines are `name: value`. It is not YAML. [mdx.rs: `top`, `front_matter`]
- `use` lines come before the text, each on one line. [mdx.rs: `top`]
- Tags and `{...}`, except in code, are replaced by numbers before Markdown is read, and put back after it. [mdx.rs: `take_out`]
- The generated module has `FRONT_MATTER`, `HEADINGS` and `Content`. [mdx.rs: `to_rsx`]
- The ids of headings are in the style of GitHub: `set-up` for `Set up`. `headings` and the page must give the same ones. [mdx.rs: `headings`]
- A code block is a `<pre tabIndex={0}>`, so that the keyboard can scroll it. A component of the app for `pre` gets no such prop.
  [mdx.rs: `to_rsx`]
- The pieces of highlighted code are all of the code, in order. [highlight.rs: `pieces`]

### Shared with the npm package

Headers, names in the address, formats and file names that the npm package knows too are changed on both sides in one commit. They are
in the table "Names shared with Rust" of [js/src/EGM.md](../../../js/src/EGM.md). A test looks on both sides for the names that it has
in backticks. When you find one that is missing there, add it.

## Side Effects

- Removes the folder `rsx` in `OUT_DIR` and makes it again, with one `.rs` file for each source. [lib.rs: `run_to`]
- In a debug build it also writes `rsx/markup.json`, with the templates of the markup: a running app can be given others without a build. `INERTIA_RSC_QUICK=false` turns that
  off. [lib.rs: `run_to`]
- Reads `OUT_DIR`, `PROFILE` and `INERTIA_RSC_QUICK`. [lib.rs: `run`, `run_to`]
- Tells cargo which files to watch, and sets `INERTIA_RSC_BUILD`, which `inertia_rsc::install!` needs.
  [lib.rs: `run_to`, `client_components`]
- The generated code registers addresses for `inertia_rsc::check_links!`, in tests only: those of a built-in `<Link>` that are written as a
  text or a `format!`, and start with one `/`. [emit.rs: `whole_file`, `address`]
- The parser, the emitter and the Markdown code use no files. Only `stale` reads the files that the manifest names.
  [manifest.rs: `stale`]

## Verification

- Run: `cargo test -p inertia-rsc-build`
- A change to the generated code: also `cargo test --workspace`, which builds the examples.
