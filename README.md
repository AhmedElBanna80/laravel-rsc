# inertia-rsc

React server components written in Rust, inside Inertia pages of a Laravel Rust app.
Not published yet: [docs/publishing.md](docs/publishing.md). How it got here:
[docs/ROADMAP.md](docs/ROADMAP.md).

[Coming from Next.js](docs/from-nextjs.md) ·
[Putting an app on a server](docs/deploying.md) ·
[Measured against Inertia and Next.js](docs/measurements.md) ·
[The interface](docs/interface.md)

To read all this as a site, made with the library itself: `examples/docs/run.sh serve`.

```rust
// resources/rsx/pages.rsx
use inertia_rsc::Node;

pub fn venue_page(name: &str) -> Node {
    <main>
        <h1>{name}</h1>
        <FavoriteButton name={name} />
    </main>
}
```

`FavoriteButton` is an ordinary React component. The markup around it is rendered by
Rust and its code is never sent to the browser.

## Set up

For an app of Laravel Rust 0.7 with Inertia and React, such as `laravel new` makes. Needs Rust 1.99
and Vite 8. Not published yet: until then, [tests/starter/run.sh](tests/starter/run.sh) shows how to
install it from this repository.

1. **Install it.** The second command changes the files of your app; look at them with `git diff`.

   ```sh
   npm install --save-exact inertia-rsc
   npx inertia-rsc init
   ```

   It edits only what it recognizes, and says what is left to you. [What it changes](#what-init-changes)
   is below. A second run changes nothing.
2. **Write a page.** `npx inertia-rsc make page Venue` makes the three files below for a page at `/venue`, and
   adds its route (`--path /venues/new` for another address). It knows the folders of Laravel's starter app, and
   overwrites nothing. By hand it is this. The markup, in `resources/rsx/venue.rsx`:

   ```rust
   use inertia_rsc::Node;

   pub fn venue_page(name: &str) -> Node {
       <main>
           <h1>{name}</h1>
           <FavoriteButton name={name} />
       </main>
   }
   ```

   The client component, in `resources/js/components/FavoriteButton.tsx`:

   ```tsx
   import { useState } from 'react';

   export default function FavoriteButton({ name }: { name: string }) {
     const [favorite, setFavorite] = useState(false);
     return <button onClick={() => setFavorite(!favorite)}>{favorite ? `♥ ${name}` : `♡ ${name}`}</button>;
   }
   ```

   The Inertia page, in `resources/js/pages/Venue.tsx`. `<Rsc>` also takes an `errorFallback`.

   ```tsx
   import { Rsc, type ServerContent } from 'inertia-rsc';

   export default function Venue({ content }: { content: ServerContent }) {
     return <Rsc content={content} />;
   }
   ```

   And the handler, in `src/http/handlers/venue.rs`. Add `pub mod venue;` to the `mod.rs` next to it, and
   `route.get("/venue", crate::http::handlers::venue::show);` to `src/routes/web.rs`. A failure in the content shows Laravel's error page, and a
   component that returns a `laravel::Result` keeps the status of its error:
   `Err(laravel::abort(404))` is a page "not found".

   ```rust
   use inertia_rsc::Rsc;
   use laravel::inertia::{self, Page, props};

   inertia_rsc::rsx_mod!(venue);

   pub async fn show(rsc: Rsc) -> laravel::Result<Page> {
       let content = rsc.render(venue::venue_page("Kasteel")).await?;
       Ok(inertia::render("Venue", props! { content => content }))
   }
   ```
3. **Start it** with `laravel dev`. Vite builds and starts the Rust app from now on.

[examples/venues](examples/venues) is a complete app, [examples/movies](examples/movies) a small one
with a database, and [examples/teams](examples/teams) one with accounts, teams and permissions.

### What `init` changes

To do it by hand, or to check it:

- **`Cargo.toml`:** `inertia-rsc` in the dependencies, and `inertia-rsc-build` of the same version in the
  build-dependencies.
- **`package.json`:** `react`, `react-dom` and `react-server-dom-webpack`, all of exactly 19.3.1. The
  script `dev` no longer starts the Rust app.
- **`build.rs`** compiles the markup:
  `inertia_rsc_build::Compiler::new("resources/rsx").run_or_exit();`
- **The middleware.** This takes the place of `inertia::middleware(HandleInertiaRequests)`, after the
  app's own. Actions run at this point, so `web` middleware that comes later does not guard them:

  ```rust
  .with_middleware(|middleware, _| {
      middleware.web(|web| {
          web.append(RequireActiveAccount); // your own, if you have any
      });
      inertia_rsc::install!(middleware, inertia = HandleInertiaRequests);
  })
  ```
- **`vite.config.ts`:** `inertiaRsc()` in the plugins, after `inertia()`. There is no list of client
  components to keep. The files that the library writes are left out of the formatter.

  ```ts
  import inertiaRsc from 'inertia-rsc/vite';

  inertiaRsc({
    serve: 'cargo run -- serve', // see "While you develop"
    lazy: ['FavoriteButton'], // yours to add: code that is fetched when a page first shows it
    keepPages: 3, // yours to add: see "Pages that stay as they were"
  })
  ```
- **`app.tsx`:** `setup: mountWithServerContent`, from `inertia-rsc`.
- **`ssr.tsx`:** a new file, which gives `renderPages` from `inertia-rsc/server` to Inertia's
  `createServer`. `{ host: '127.0.0.1' }` keeps other machines from asking Node for pages: Inertia's own default is
  every network. The Rust app asks for them at `127.0.0.1:13714`. Options of `app.tsx` that change the HTML, such as `title`, belong in both.
  For another port or computer, `inertia_rsc::node_at` tells Inertia and this library:

  ```rust
  impl inertia::Middleware for HandleInertiaRequests {
      fn configure(&self, config: inertia::Config) -> inertia::Config {
          inertia_rsc::node_at(config, "http://10.0.0.5:13714")
      }
  }
  ```

  It takes the place of `config.ssr(…)`, with options such as `except`, and there is one address for the whole app. The
  Rust app does not need the bundle `bootstrap/ssr/app.js` then, unless the address is `localhost` or `127.0.0.1`, as for two
  containers that share one. `createServer` takes the `host` and the `port`. Anyone who reaches that address can ask for
  pages, so keep it in a private network. On another computer let it be one process: with `cluster: true` the slow parts have
  no HTML before the scripts run.
- **`AGENTS.md` and `.agents/skills`**, if your app has them, as Laravel's starter app does: a skill that sends coding agents to the
  [guide](js/agents/guide.md) of the version that is installed.
- **`.env` and `.env.example`:** `INERTIA_SSR=true`. Without it the first visit has no HTML until the
  scripts have run.

The client folder is `resources/js/components`. When there are files in it that are no client components,
`init` takes `resources/js/client`: the same path in `.client_dir(...)` in `build.rs` and in `clientDir` in
`vite.config.ts`.

### A new version

The version is in `package.json` and twice in `Cargo.toml`, and all must agree. This changes them together, from the newest version or
one that you name, from 1.25.0 on, as in `inertia-rsc@1.25.0`:

```sh
npx inertia-rsc@latest upgrade
```

- It writes the exact versions, and that of React where this library needs another one. Then it installs the packages (`--no-install` leaves that to you). After that, run `npx inertia-rsc props` and `cargo build`, which brings `Cargo.lock` up to date. `npx inertia-rsc doctor` tells whether all agree.
- It tells what your app may have to change by hand between the two versions.
- It stops, before it changes anything, when `package.json` or a `Cargo.toml` that it would change has changes that are not committed, so that `git diff` shows what it did. Without git it cannot know.
- It also stops when the app is on another version of Laravel than this library needs, when the app has a newer version of the library already, and when `package.json` or `Cargo.toml` does not have the library.
- What is not written as a version, such as a folder, is left to you, and it says so.

### How large the scripts are

`vite build` tells it, compressed with gzip:

```text
inertia-rsc: the scripts of a page, compressed
    133.3 kB  resources/js/app.tsx, on every page
    + 0.6 kB  resources/js/pages/Steps.tsx
    + 0.3 kB  <FavoriteButton>
```

- **Every page** loads React, Inertia, this library and all client components that are not in `lazy`, whether it shows them or not. What you
  write in Rust adds nothing, and Vite does not know those pages: you see the `.tsx` page that they use, mostly `Show.tsx`, and not their names.
- **What comes on top** is the file of a page in `.tsx`, and a component of `lazy`, or a file or package of `dynamic` or of a plain `import()`, when a page first shows it.
  A page that shows two loads both.
- **A limit:** with `inertiaRsc({ scriptLimit: 150 })` the build fails when a page needs more than 150 kB with one of these on top, and names it:
  `a page with <Chart> loads at least 171.6 kB: 133.3 kB as every page, and 38.3 kB more`. It looks at one at a time, because Vite does not
  know which of them a page shows together. Vite has emptied `public/build` by then, so do not build in the folder that visitors use.
- **Not counted:** styles, web workers, and scripts from elsewhere, such as those of `<Script>`.

### When something is not right

```sh
npx inertia-rsc doctor --url http://localhost:8000/venue
```

It compares the versions, reads what `init` writes, and says what to repair. With `--url` it also asks the
running app whether that page arrives as HTML. Without server rendering a page works too, only later and not
for every search engine, so nothing else tells you.

Every `.tsx` or `.jsx` file in the client folder whose name starts with a capital letter is a
client component, and needs a default export. The name is that of the file alone:
`components/venues/Card.tsx` is `<Card>`, and two of one name are an error. Keep other
files, such as helpers, elsewhere, in lower case, or in a folder that starts with `_`. After you add one, Vite has it at once; Rust compiles
again before an `.rsx` file can use it.

Rust and the scripts carry an id of the client components and their props. In production, when the
two differ, the page is loaded again once; if they still differ, `errorFallback` is shown
and the error names both.

In production, build with `npm run build:ssr` and run Inertia's Node process with `NODE_ENV=production`:
`NODE_ENV=production npm run ssr`. All else that a server needs, with a container file, is in
[Putting an app on a server](docs/deploying.md).

**Large pages and many visitors.** React makes the HTML of a first visit, and one Node process uses one core for it.
Inertia can start one for each core, in `ssr.tsx`: `{ host: '127.0.0.1', cluster: true }`. In
[a measurement](docs/measurements.md#several-node-processes) with 1000 rows, eight of them answered about four times as many visitors a second, with
about six times the memory. A single visitor waits just as long.
With `cluster: true`, one that crashes is started again. When ten in a row end before they can answer, for example with a
broken build, no more are started, and the command ends with an error after the last one. Without it, let the program that starts your server do that.

### Browsers

Chrome and Edge from 112, Firefox from 114, and Safari from 16.4: almost the same as Vite builds for. Each week the checks of the
examples run in Chromium 112 as well, and those of two of them in Firefox 113. Left out there: what happens after a lost live connection, which our tool cannot
cut in an old browser, and the types of a change of page, which these browsers do not have. Safari is tried in a new version only. For all of them a test
compares the browser functions that this package's TypeScript uses with MDN's data. That says nothing about the packages that it uses, and nothing about your own code.

In Chrome 111, which Vite still builds for, React does not see which button of a form was pressed.

## While you develop

With `serve: 'cargo run -- serve'`, Vite's dev server also runs the Rust app. After a change to
an `.rsx` or `.rs` file it builds the app, starts it again, and tells open pages to fetch their
content. What was typed and opened stays. An error of the compiler is shown on the page, with the
line in your `.rsx` file, until it is repaired.

A TypeScript error in a client component is on the page too, also without `serve`, in a box that you can hide. Until it is repaired,
Rust [does not check](#props-of-client-components) what that component is given.

- Start only Vite then, not the app. The command must start with `cargo run`; its options are used
  for the build too.
- **A change of only the markup is on the page in less than half a second**, before the app is built again: new, other, moved and removed tags,
  also around `{…}` and components; texts; and plain attributes such as `className`. This works in Markdown too, and in markup that is given to
  a prop, such as `fallback={<p>…</p>}`. Vite gives the running app the new markup, and the build follows as always. Only a debug build can
  do this: a release build has its markup in the program.
- **These still wait for the build:**
  - Rust code, also a new, changed, moved or removed `{…}`, and everything around the markup. A text alone in the braces is no Rust code.
  - Components and their props, such as the `href` of a `<Link>`.
  - The first child of a component that had none, and removing the only one.
  - Anything around or beside a `{…}`, or a component with props, that is alone in a `<Suspense>`.
  - In Markdown, headings, the address of a link, numbered lists that do not start at 1, and tags that a component of yours draws.
- While a change in an `.rs` file is still being built, new markup is shown with the old code for a moment. After a change of the code in an
  `.rsx` file, new markup waits for that build too. A `build.rs` that is slow, or that
  makes something else without cargo, turns this off, and Vite says so. Not tried on Windows.
- Any other change in the movie app is on the page after about 4 seconds, half of it for
  the build. Put `debug = "line-tables-only"` under `[profile.dev]` in `Cargo.toml`: it made that
  build about a third faster.
- The old server gets a third of a second to finish what it is doing. Then it is stopped.
- A change that is not noticed: a Mac on which many files change reports some late or never. Start Vite with
  `CHOKIDAR_USEPOLLING=1`, and it compares the files itself.

**Where the time goes.** While Vite's dev server runs, record a page in the Performance panel of Chrome's developer tools.
The track "Server Components" has each async component, when it started and how long it took, as in Next.js. Cached ones
are marked `[Cache]`. A page from `#[stored_page]` has no times. Queries are in Laravel's own log.

### Test a page

`testing::show` runs a page or a component in a normal Rust test, without a browser, and waits for its slow parts:

```rust
#[laravel::test]
async fn a_venue_can_be_a_favorite() {
    let page = inertia_rsc::testing::show(venue::venue_page("Kasteel")).await.unwrap();
    page.assert_see("Kasteel").assert_dont_see("Loading");
    assert_eq!(page.find("FavoriteButton").prop("name"), "Kasteel");
}
```

- `page.at_first()` is the page as it is before the slow parts have come, with their fallbacks. That is what
  a click on a link shows. With an async component outside `<Suspense>`, the first document of a visit has all of it at once.
  What asks a database, or anything else of tokio such as its `Mutex`, always counts as slow here, also when the answer is
  there at once. A visitor then sees no fallback, but a test must not depend on that.
- `find` takes a tag, `.class`, `li.class`, `#id` or the name of a client component, `main li` for one inside another, and
  `h1, h2` for one of both. The rest of CSS is an error. `find_all` gives all of them. What
  is found has the same functions, so `page.find(".reviews").assert_see("Loud")` looks only there.
- `prop` gives a prop as JSON. A promise is awaited, and of markup you get the text.
- Of `dangerouslySetInnerHTML` you see the text, but `find` does not look in it.
- Client components do not run: of those you see the props, and what is between their tags.
- A component that fails is the error of `show`.
- With an `Application` as its argument, as in Laravel's own tests, the test can use the database and the cache.
- Handlers, middleware and redirects are tested with Laravel's own test requests.

An [action](#server-actions) is called as its component calls it, on a page of the app, and with its arguments bound:

```rust
use inertia_rsc::testing;

#[laravel::test(app = crate::testing::create)]
async fn a_guest_removes_nothing(app: Application) {
    let response = testing::action(&app, "/venue", remove_note.bind(7)).await;
    response.assert_unauthorized();
}
```

- This one is in `src`. In the folder `tests`, `#[laravel::test]` is enough.
- `testing::action` gives Laravel's own test request, so `acting_as(&user)` and `with_session(…)` go after it, and
  `assert_forbidden()` on what comes back. The middleware of the app runs too.
- `testing::submit(&app, "/venue", add_note.bind(before), [("text", "Hello")])` is for an action that takes `FormData` last.
- `testing::answer(&response).result` is what it returned, as JSON, and `.redirect` where it sent the visitor. It fails when
  the action did.

#### In a browser

What needs a browser, such as a click on a client component, you test with Playwright. `inertia-rsc/playwright` has what such a
test needs to know about a page. It brings no browser and no test tool of its own:

```sh
npm install --save-dev @playwright/test axe-core
```

```ts
import { expect, test } from '@playwright/test';
import axe from 'axe-core';
import { barriers, hydrated, streamed } from 'inertia-rsc/playwright';

test('a venue can be a favorite', async ({ page }) => {
  await page.goto('/venue');
  await hydrated(page); // A click before that is lost.
  await page.getByRole('button', { name: '♡ Kasteel' }).click();
  await expect(page.getByRole('button', { name: '♥ Kasteel' })).toBeVisible();

  await streamed(page);
  expect((await barriers(page, axe)).found).toEqual([]);
});
```

- `hydrated(page)` waits until React has taken over what is there. Slow parts may still be on their way.
  `hydrated(page, '.search')` waits only for the first element that matches.
- `streamed(page)` waits until no `<Suspense>` shows its fallback, and React has taken over all of it. After a click, first wait for
  something of the new page: until that comes, the old one is there, and complete.
- `barriers(page, axe)` looks with [axe](https://github.com/dequelabs/axe-core) for what keeps people from using the page as it is now:
  a picture without a text, a button without a name, a text that is hard to read. It first waits for what is moving to end. `found` has what is wrong, and `undecided`
  what you have to look at yourself. It does not look into frames, and no tool finds everything.
- `hydrated` and `streamed` take `{ timeout }` in milliseconds as their last argument.
- `instant` shows [what a click has on screen at once](#pages-that-appear-at-once).

Put it in `tests/browser/venue.spec.ts`. Playwright needs a browser once, `npx playwright install chromium`, and has to know where the app is:
`testDir: 'tests/browser'` and `use: { baseURL: 'http://localhost:8000' }` in `playwright.config.ts`. Start the app, then `npx playwright test`.

### Links that lead somewhere

As `typedRoutes` in Next.js, from the routes of your app. This test fails when a `<Link>` in an `.rsx` file leads to none of
them, and says in which line:

```rust
use inertia_rsc::check_links;

#[laravel::test(app = crate::testing::create)]
async fn links_lead_somewhere(app: Application) {
    check_links!(app);
}
```

- Put it in the crate with the `.rsx` files, under `src`. In the folder `tests` it sees no links.
- It sees addresses that are written in the `href`: `"/films"` and `format!("/films/{}", film.id)`. A file in `public` is fine too.
- It cannot read an address that starts with a prefix from a setting, such as `format!("{}/films", prefix())`. For that,
  [examples/docs](examples/docs) has a test that asks the app for each link on its pages.
- It also writes `resources/js/server/app-routes.d.ts`, which you commit. From then on TypeScript refuses other addresses in
  `<Link>` and `useRouter`. One that you compute needs a word: `address as Address`, a type from `inertia-rsc/navigation`.
- TypeScript cannot say "one part of a path", so it takes `/films/7/anything` for `/films/{film}`. It does not know the files
  in `public`: use an `<a>` for those.

### Formatting

`npx inertia-rsc fmt` formats the files in `resources/rsx`, or those that you name. `--check` only lists what is not formatted,
for CI. rustfmt does the Rust, with your `rustfmt.toml`, and must be installed. In the markup your line breaks stay, except in a line that is too long.
A file that it cannot format without changing what it means, it leaves alone.

### In your editor

For VS Code, [install the extension](editors/vscode/README.md): colours, closing tags, the compiler's errors at their
place in the `.rsx` file, props while you type, and a jump from `<Card` to its file.

Your editor's "format" works in these files too.

For Zed, [install its extension](editors/zed/README.md). For Neovim and Helix, [take the settings from here](editors/README.md). Other editors can start the same language server, for files that end in `.rsx`: `npx inertia-rsc lsp`, over
stdin and stdout. It builds the app when a file is saved, with `cargo build`, or with the command in
`initializationOptions.build`. With the command that your dev server uses nothing is built twice.

- What you type is checked when you save it.
- It reads `resources/js/client-props.json`. With another place for it, client components are not known.
- Completion knows the components and their props. For the Rust in the file it asks rust-analyzer, which does not read
  `.rsx` files itself: fields, functions, what they are and where. `rustup component add rust-analyzer rust-src`
  installs it. The first answer takes a while, 17 seconds in the movie app, and later ones a few hundredths of a second.
- That rust-analyzer is one of its own, next to that of your `.rs` files, and took 2 GB of memory there. It starts when you
  first type in an `.rsx` file, or ask what something in it is, and stops five minutes after you close the last one. `rustAnalyzer: false` in
  `initializationOptions`, or `rsx.rustAnalyzer.enable` in VS Code, leaves it out.

## Props of client components

The `.tsx` file says what a component accepts, and the Rust build checks each use of it:

```text
error: resources/rsx/pages.rsx:7:9: <FavoriteButton> has no prop `title`. Its props are: name: string
error[E0277]: `u32` cannot be passed to a client component prop of TypeScript type `inertia_rsc::props::ts::string`
```

- **How it knows:** the Vite plugin reads the props with TypeScript and writes
  `resources/js/client-props.json`, next to the components' folder. Commit it. Without
  Vite, `npx inertia-rsc props` writes it. The Rust build stops when it is out of date;
  `npx inertia-rsc props --check` is for CI.
- **Structs:** `<VenueMap venue={&venue} />` takes any Rust struct that has the fields the
  `.tsx` file declares, with `postal_code` for `postalCode`. Only those fields are sent, so
  the struct may hold private data and need not be serializable. The fields must be visible
  in the `.rsx` module and `Clone`. If names differ, write the object there:
  `client::VenueSummary { id: 1, name: "…" }`.
- **Enums:** `<SearchBox sort={search.sort} />` takes an enum without data that has `#[inertia_rsc::typescript]`, for a prop such as
  `sort: 'title' | 'rating'`. It is sent by the name that serde's attributes give it, so do not write its `Serialize` by hand. A name that the component does not know stops `cargo build` and
  `cargo test`, and not `cargo check`: "prop `sort`: the text "reviews" is not one that the component knows". The component may know more.
  Not accepted: an enum with a skipped name, with `cfg_attr`, with `#[ts(rename)]` or `#[ts(type)]`, or with `rename(serialize = …, deserialize = …)`. The movie app's search box has one.
- **Optional and `| null`:** a text or number can be passed as it is or as an `Option`; an
  object must be an `Option`.
- **Promises:** a prop of type `Promise<T>` takes a call of an `async fn` without `.await`:
  [see below](#a-promise-for-a-client-component).
- **Refused:** objects that contain themselves, and objects with a field that a Rust struct
  cannot have, such as `aria-label`. Declare those as `unknown` to send any value.
- **Functions:** a Rust action, and nothing else. Its arguments and its answer are checked, objects field by field:
  "`body` of `Draft`: the component can leave it out, and the action needs it". Such a mistake in an object stops
  `cargo build` and `cargo test`. `cargo check` does not see it. The struct needs `#[inertia_rsc::typescript]`.
- **Not checked:** `any`, mixed types such as `string | number`, `Record`, tuples, and
  types from packages accept every value that can be written as JSON. A struct is then
  sent whole. A text for
  `'info' | 'warning'` that comes from a variable, or an enum that a promise gives by itself or in a list, is checked when the page is made, in
  debug builds only.
- **Errors in types** name the generated file, with the line of your `.rsx` file.
- **When a component has a TypeScript error**, for example because it imports an action
  that Rust has not written yet, the Rust build warns and does not check it. An enum
  without data that has `Serialize` is sent as it is, unless serde writes it as an object, as with `tag`. A page that gives it a struct, a map or an enum with data fails when it is opened,
  until the file is right, because only the types of the component say which fields the browser may have. `vite build` stops.

## Files, links and attributes

- **Folders:** `rsx_mod!(venues::card);` loads `resources/rsx/venues/card.rsx` as the module
  `card`. As with `use`, only the last name counts.
- **`<Link href="/venues">`** is Inertia's link, without an import. `prefetch` fetches the page
  when the pointer rests on the link, and `cacheFor="1m"` says how long it is used. An address
  outside the app becomes an ordinary link. It also takes `replace`, `preserveScroll`,
  `preserveState`, `viewTransition`, `className`, `id`, `title`, `target`, `rel`, `style`,
  `aria-label` and `aria-current`. While its page is on the way it has the attribute
  `data-loading`, for CSS. `prefetch="shell"`: [see below](#pages-that-appear-at-once).
- **`<Head>`** sets the title of the page and its `<meta>` and `<link>` tags:

  ```rust
  <Head>
      <title>{&movie.title} - Movies</title>
      <meta name="description" content={&movie.summary} />
  </Head>
  ```

  They change with the page. In the first HTML they are in the document's head when they are
  ready together with the page. From a `<Suspense>` they follow by script, except for
  crawlers, which get them at once. A title is used as it is, without your
  `title_template` or the `title` option of `createInertiaApp` in that HTML.
- **`<Form action="/search">`** is a form whose fields go into the address, without loading the
  document, like `next/form`. It takes `replace`, `preserveScroll`, `preserveState`,
  `className`, `id`, `role`, `style` and `aria-label`. To change something, use an action in a
  `<form>`.
- **A component of your own** with one of these names takes its place: a client component, a
  function in the file, or one that a `use` line names.
- **`dangerouslySetInnerHTML={html}`** on an HTML element puts in a text without escaping it, for
  Markdown or the content of a CMS. Unlike in React the value is the text itself. **Whoever
  writes that text can run scripts in your page**, so clean it first unless you trust them.
- **`ssrFallback`** on a client component is shown in its place while its code is still being
  fetched (`lazy`), and in the HTML when it fails in Node.
- **`{...values}`** passes many attributes. On an HTML element it takes `inertia_rsc::Props`,
  and what is written later wins, as in React. On a server component it is Rust's `..values`,
  such as `<Card {...CardProps::default()} title="x" />`: it must come first, and the others
  win over it. A client component does
  not take it, because each of its props is checked by name.

## Slow parts

As in Next.js, the page is sent at once and each slow part follows when it is ready:

```rust
<Suspense fallback={<p>Loading reviews…</p>}>
    <Reviews venue={venue} />
</Suspense>
```

`Reviews` is an `async fn Reviews(props: ReviewsProps) -> Node`, or one that returns a
`Result`. Its props must be owned or `'static`, because it outlives the handler: `id={venue.id}` or `name={venue.name.clone()}`,
not `name={&venue.name}`.
`{reviews(venue).await}` works too.

- **First visit:** one response, which stays open. The page can be used meanwhile. Each
  slow part comes as HTML, made by Inertia's Node process, so it is visible before the
  scripts have loaded.
- **Crawlers** get the page when all of it is ready, with everything in its place. They
  are known by their `User-Agent`. Where a part fails, they get its fallback.
- **Navigation:** one request too. The page appears with its fallbacks, and the slow parts
  follow in the same answer.
- **A second request** for the slow parts is made after going back to a page, for a page
  that was prefetched more than a minute before, and after every navigation if the app
  gives Inertia an HTTP client of its own. The handler then
  runs again, so it must not change data.
- **`router.reload()`:** what is on screen stays until the new version is ready. If the
  request fails, it stays and the error is reported. A slow part that fails in Rust is
  shown as failed, also when it was fine before.
- An async component without a `<Suspense>` around it makes the whole page wait.
- **Partial reloads, deferred props, `POST`:** wait for everything.
- A slow part that fails: see [Errors](#errors).
- With a Content-Security-Policy, call `laravel::view::use_csp_nonce`: the inline scripts
  that carry the slow parts use that nonce.
- A proxy that buffers responses delays the slow parts. Middleware that compresses must
  come before `inertia_rsc::install!`. After it, pages are sent without compression,
  because nothing can be added to a compressed page.
- In production, React cannot tell a slow part from a client component that failed in
  Node, so that failure is not reported. The development build does report it.

Inertia's `<Deferred>` works around an `<Rsc>` too. The content then comes at once, when all
of it is ready. Return the `Result` of `rsc.render` from `inertia::defer`; with `.rescue()`
a failure shows the `rescue` of `<Deferred>`.

### A list that grows

The next rows come while the visitor scrolls, with Laravel's pagination. The handler reads as many as the visitor has
by now, and gives the address for more:

```rust
async fn feed(rsc: Rsc, list: LongList<20>) -> laravel::Result<Page> {
    let posts = Post::query().latest(Post::created_at).simple_paginate(list.rows()).page(1).await?;
    let more = list.more(posts.has_more_pages());
    let content = rsc.render(posts::feed(posts.items(), more)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}
```

```rust
{more.map(|more| <Link href={more} whenVisible>Show more</Link>)}
```

- `whenVisible` follows the link when it is less than 400 pixels below the screen. What is on the page stays, and slow parts do not go
  back to their fallbacks. Without JavaScript, or when a request has failed, it is a link to click.
- **All rows are asked for again each time**, so they are as they are now, also after an action. A row that others add at the top
  does not make another one appear twice. In the team app 200 rows took 1.5 ms and 91 KB, and 1000 rows 7 ms and 440 KB,
  before compression.
- `.page(1)`: the list starts at the first row, also when someone writes `?page=2` in the address.
- There are at most 1000 rows, or 200 with `LongList<20, 200>`. After those, `more` gives `None`.
- The number is in the address, as `?rows=40`, so a page that is loaded again or gone back to has the same rows. One list on each page.
- Slow parts of the page run again too. With `#[use_cache]` the new rows need not wait for them.
- In a box that scrolls by itself, the rows are asked for when the link is in view, and not before.

### A promise for a client component

As in Next.js, a client component can wait for data itself. Rust passes the call without
`.await`, and the component reads it with React's `use`:

```rust
pub fn dashboard(team: Team) -> Node {
    let stats = data::stats(team.id); // Not awaited. It owns what it uses.
    <Suspense fallback={<p>Loading chart…</p>}>
        <StatsChart stats={stats} />
    </Suspense>
}
```

```tsx
export default function StatsChart({ stats }: { stats: Promise<Stats> }) {
  const { revenue } = use(stats);
```

- The value is checked against `Stats` like any other prop, and only the declared fields are sent.
- The future may give the value or a `Result`. A failure reaches the nearest `ErrorBoundary`.
- Rust starts the work when it sends the page, not at the call.
- Only a prop itself can be a promise, not a field of an object or an item of a list.
- Without a `<Suspense>` around it the page waits for the value.

### An answer that is still being written

`text_stream` shows a text while a language model writes it. It takes any stream of `Result<String, _>`, and
with `inertia-rsc = { version = "…", features = ["ai"] }` in `Cargo.toml` what Laravel's AI streams. Laravel chooses
the model, by `AI_PROVIDER` and that provider's key in `.env`:

```rust
use inertia_rsc::{text_stream, Node};
use laravel::ai;

struct AnswerProps { question: String }

async fn Answer(props: AnswerProps) -> Node {
    let answer = ai::agent("You know about castles.").prompt(props.question).stream();
    <p className="answer">{text_stream(answer)}</p>
}
```

- **In a `<Suspense>`:** its fallback shows until the first word is there. Then the text grows about three times a second,
  as often as React shows new parts. A first visit gets it in its HTML, and the rest of the page works meanwhile.
- **Leaving stops the model:** closing the tab, or going to another page after a visit. A first visit is one document,
  and that goes on until the tab closes or loads another document.
- **White space** is as the model writes it: `white-space: pre-line` in CSS shows its paragraphs.
- **It is asked again** by a reload, by going back, and after an action on that page. Keep the answer when `Event::Finished`
  has the `finish_reason` `Stop`, and show that the next time: [`examples/movies/src/ask.rs`](examples/movies/src/ask.rs)
  does. With another reason the answer was cut off. Laravel's `on_finish` does not run here, since the page
  reads the stream event by event.
- **An error**, also in the middle, reaches the nearest `ErrorBoundary`. That replaces the text from before it too.
- Each request costs money, so limit them with Laravel's `Throttle`, for each visitor first, then with `.global()` for
  all: in the other order one visitor can use up what is for everyone. `max_tokens` limits the length of an answer. Do not `prefetch` a link to such a page.

### Read once for each request

When several components need the same data, `#[once_per_request]` reads it once, like
React's `cache`:

```rust
#[once_per_request]
pub async fn current_team(user: i64) -> laravel::Result<Team> { … }
```

- Calls with the same arguments share one result, also when they run at the same time.
  Arguments are owned and implement `Serialize`; the result is `Clone`.
- The page that is refreshed after an action reads again, and so does everything after an
  `update_tag`.
- A `#[use_cache]` function has values of its own, as in Next.js. In a task that it spawns, only
  a call made before that has them: `spawn(film(1))`, not `spawn(async { film(1).await })`.
- **Prefer it to `#[laravel::once]`** for what a page shows. Laravel's keeps its values for the
  whole request, also after an action and inside cached functions, so old data could be
  cached for everyone.

### Work after the response

`after` is for what the visitor need not wait for, as in Next.js:

```rust
inertia_rsc::after(async move { stats::count_visit(venue).await }).await;
```

- It works in handlers, server components and actions. The `.await` only registers the work.
- It starts when the whole response has been sent, with its slow parts. It also starts when that
  is an error or a redirect, or when the visitor has left.
- The work returns nothing or a `Result`, whose error Laravel logs. It cannot change the session
  or cookies.
- It is lost when the server stops. For what must not be lost, use Laravel's queue.

## Pages that appear at once

`<Link href="/venues" prefetch="shell">` fetches what the page has ready at once, when the link
scrolls into view. On a click that is shown without waiting, with the fallbacks of the slow parts,
while the page itself is fetched. It then takes its place, in the same elements.

- **What it costs:** the handler runs once for each link that comes into view, and again on the
  click. Slow parts are started and stopped at once. Four are fetched at a time, and none when
  the browser asks to save data. Next.js can use one shell for many links; here each address
  has its own, because only the handler knows what it shows. So use it where a visitor
  probably goes next, and `prefetch` for the rest.
- **How long it is kept:** five minutes, or until an action or a request that is not a `GET`.
  A visitor may see old content for the moment that the page takes to arrive. After five minutes
  it is fetched again when the link comes back into view or the pointer is on it.
- A page that has no `<Suspense>` around its slow parts is fetched whole.
- It uses Inertia's instant visits. If the page itself then answers with a redirect or an error,
  Inertia handles that as always.

**When a page is not instant.** A slow component without a `<Suspense>` around it keeps the visitor on the old page. While
Vite's dev server runs, the browser's console then names it, with the time that it took. It says so from 50 ms, and not for
a `#[use_cache]` function or while a stored page is made. It does not see what the handler waits for before it calls `render`. If a page is to wait,
write `rsc.instant(false).render(…)`.

A test with Playwright sees everything that is not there at once, also a slow handler:

```ts
import { instant } from 'inertia-rsc/playwright';

await instant(page, async () => {
  await page.getByRole('link', { name: 'Dunes' }).click();
  await expect(page.getByRole('heading', { name: 'Dunes' })).toBeVisible(); // From the shell.
});
await expect(page.getByText('f/8')).toBeVisible(); // The slow part.
```

### Pages that stay as they were

With `keepPages: 3` in `vite.config.ts`, the last three pages that the visitor left stay in the
document, hidden, as Next.js does with `cacheComponents`. On return, what was typed, opened and scrolled is
still there, and the content is refreshed in place. That goes for the back button and for a link to the same
address.

- **Effects are cleaned up** while a page is hidden and run again on return. State stays, so a
  dialog that was open is open again.
- **When someone signs in or out**, the hidden pages must go. That happens after a request of Inertia
  that is not a `GET`, and after an action that redirects. If yours does it in another way, call
  `forgetPages()` from `inertia-rsc`. The browser's own history is Inertia's: see its
  `clearHistory`.
- Layouts are not part of a page and stay on screen. A page with another layout is not kept.
- Hidden pages are still in the document: `document.querySelector` and tests can find elements
  in them. Ids that two pages share are there twice.
- `<Link preserveState>` and the like work as before. A form that returns to its own address starts
  that page anew.

After an action, going back also fetches a page again, with or without `keepPages`: the browser's history has it from
before the change.

## Moving around

These work in client components as they do in Next.js, on top of Inertia's router. What `usePage`
gives still works.

```tsx
import { usePathname, useSearchParams, useParams, useRouter, useLinkStatus } from 'inertia-rsc/navigation';
```

- `useParams` has what the route names in the address, and `useSelectedLayoutSegments('/films')` has the
  parts of the path after `/films`.
- `<Link onNavigate={…}>` can stop a visit, and `transitionTypes={['slide']}` names a view transition.
- `import dynamic from 'inertia-rsc/dynamic'` loads a component when it is first shown, also with
  `ssr: false`. Until its code is there, the server's HTML stays as it is, also when the props change meanwhile.
- `<Script src="…" strategy="afterInteractive" />` needs no import in `.rsx` files. Code between the tags of a
  `beforeInteractive` script runs when the page is interactive; a script with a `src` runs before.
- `useReportWebVitals` is in `inertia-rsc/web-vitals`.
- With `offline: true` in the options of the Vite plugin, visits and actions wait for the connection, and
  `useOffline` from `inertia-rsc/offline` says so. An action whose answer was lost is sent again, so
  make it safe to run twice. When the server can be reached, a request that failed is an error at once.

### Filters in the address

A page that reads `/films?genre=Crime&page=2` has `searchParams` in Next.js: texts, which the page checks itself. Here a struct
says what the page reads, and the links to the page use the same struct:

```rust
use inertia_rsc::{page_query, Rsc};
use laravel::inertia::{self, props, Page};
use laravel::prelude::*; // with Laravel's `Query`, and not the one of axum

#[page_query("/films")]
#[derive(Clone)]
pub struct Search {
    #[default]
    pub genre: String,
    #[default = 1]
    pub page: u32,
    pub year: Option<u32>,
}

// The route is yours to add, as always: route.get("/films", films);
async fn films(rsc: Rsc, Query(search): Query<Search>) -> laravel::Result<Page> {
    let found = data::films(&search.genre, search.year, search.page).await?;
    let content = rsc.render(pages::films(&search, &found)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}
```

In Next.js a link to the next page is `<Link href={{ pathname: '/films', query: { ...searchParams, page: page + 1 } }}>`. In an `.rsx`
file it is this. Rust checks the names and the types, and `&` or a space in a genre is safe:

```rust
<Link href={Search { page: search.page + 1, ..search.clone() }.href()}>Next</Link>
<Link href={Search { genre: "Crime".into(), page: 1, ..search.clone() }.href()}>Crime</Link>
```

In a client component, `href` takes the same names and types:

```tsx
import { href, useRouter } from 'inertia-rsc/navigation';

export default function GenreSelect({ genre, genres }: { genre: string; genres: string[] }) {
  const router = useRouter();
  return (
    <select value={genre} onChange={(event) => router.push(href('/films', { genre: event.target.value }))}>
      {genres.map((name) => <option key={name}>{name}</option>)}
    </select>
  );
}
```

It writes only what you give it: here the year goes, and the page is the first again.

It needs TypeScript 5.4, and knows them from `app-routes.d.ts`, which the test with [`check_links!`](#links-that-lead-somewhere) writes: run `cargo test` after
a change of the struct. [examples/movies](examples/movies) has a whole page with links, a search box and a select.

- `#[page_query]` adds Laravel's own `#[laravel::query]`. So a wrong value in the address, such as `?page=abc`, becomes the
  default, and `#[validate(…)]` works.
- **Each field needs a default:** `#[default]`, `#[default = 1]`, or `Option`. Do not derive `Default`, `Serialize` or `Deserialize`: the
  struct has them.
- **With `{…}` in the path**, `#[page_query("/films/{film}/reviews")]`, give a value for each: `.href(film.id)` in Rust, and
  `href('/films/{film}/reviews', { page: 2 }, { film: 7 })` in TypeScript. `{film?}` and `{*path}` are not supported.
- **What is left out:** Rust leaves out each field that has its default. TypeScript does not know the defaults, and leaves out
  `undefined`, `null` and `''`.
- **Empty is the default:** with `#[default = "nl".into()] language: String`, no address can say "no language", because Laravel
  reads `?language=` as `nl`. Use an `Option` for that. An empty list is the default too.
- **Fields** are numbers, texts, bools, enums without data, and `Option` and `Vec` of these. An enum needs
  `#[inertia_rsc::typescript]` above `#[derive(Clone, Serialize, Deserialize, Enum)]`. `Enum` is in `laravel::prelude`.
  Another name in the address: `#[serde(rename = "p")]`, and not `#[ts(rename)]`.
- A client component takes the enum [as a prop](#props-of-client-components). Write its names there, `sort: 'title' | 'rating'`: with a type
  that is imported from `app-routes.d.ts`, each new page makes `client-props.json` out of date.
- One struct for each route. `check_links!` fails when the app does not have that route. It does not see whether the handler
  reads the struct.
- An address that you write as text still works, and only its path is checked.
- **Laravel's paginators** make links of their own, with only the page number. `.with_query_string()` keeps the rest.

### Accessibility, styles and measurements

**Screen readers** hear of each visit, as in Next.js: the title of the new page, or else its first heading, or else its
address. So give each page a `<Head><title>`.

**The keyboard:** a code block of Markdown can have the focus, so that the arrow keys scroll its long lines. A component of
yours for `pre` needs `tabIndex={0}` itself.

**What has no name.** The build warns in the terminal, with file and line, about an `<img>` without `alt`, and about a button, a link or a field
that has no name, such as `<button><svg>…</svg></button>`. It says nothing when it cannot know: with an expression, a
spread or a component in it, or, unless it is a picture, in a component of yours that may bring the name. For a button or a field with an `id`, a `<label>` can be anywhere. A field
must also be in a `<form>`, or another element that cannot be in a `<label>` of another file, but not an `<input>` of the type `button` or `image`. What is hidden is left out, and so is what
Markdown writes itself. If it is meant so, say why in a comment on the same line, or alone on the line above:

```rust
pub fn zoom() -> Node {
    <div id="map">
        {/* allow-unnamed: the script of the map names it */}
        <button className="zoom"></button>
    </div>
}
```

**Find the rest in a browser:** the browser checks of the examples look at their pages with
[axe](https://github.com/dequelabs/axe-core), in light and dark, and at some of them after something has opened. For your app there is
`barriers`, for [a test in a browser](#in-a-browser). Such a tool finds only some of the faults.

**CSS-in-JS:** `useServerInsertedHTML(callback)` from `inertia-rsc/navigation` sends the styles that a library has collected
with the HTML that needs them. They get no CSP nonce.

**Web Vitals:** with `webVitalsAttribution: true` in `vite.config.ts`, `metric.attribution` of `useReportWebVitals` tells
what caused each measurement.

### Scripts of others, and consent

`inertia-rsc/third-parties` has the components of `@next/third-parties/google`: `GoogleAnalytics`, `GoogleTagManager`,
`GoogleMapsEmbed`, `YouTubeEmbed`, `sendGAEvent` and `sendGTMEvent`. **Unlike in Next.js, nothing is asked of Google before
the visitor agrees.** The question is yours:

```tsx
import { GoogleAnalytics, setConsent, useConsent } from 'inertia-rsc/third-parties';

export default function Analytics({ answer }: { answer: boolean | null }) {
  const { analytics } = useConsent({ analytics: answer }); // `undefined` until there is an answer.
  return (
    <>
      <GoogleAnalytics gaId="G-XYZ" />
      {analytics === undefined && (
        <p>
          May we count your visit? <button onClick={() => setConsent({ analytics: true })}>Yes</button>
          <button onClick={() => setConsent({ analytics: false })}>No</button>
        </p>
      )}
    </>
  );
}
```

`setConsent` also writes the answers in the cookie `rsc_consent`, so that Rust knows them, and the first HTML does not ask
a visitor who has answered. In a layout or a stored page, this belongs in a `<Suspense>`:

```rust
pub async fn analytics() -> laravel::Result<Node> {
    let consent: Consent = connection().await.extract().await?;
    Ok(<Analytics answer={consent.answer("analytics")} />)
}
```

- A handler takes `consent: Consent` as an argument. `consent.allows("analytics")` is `true` after a yes.
- In an Inertia page without server components, `useConsent()` works too. Until the scripts run, nothing is answered there.
- **Analytics and tags** ask for the purpose `analytics`. Events before that are dropped, and not sent later.
  `gtmScriptUrl` can be a path on your own site.
- **Maps and videos** ask for `media`. Until then there is a button of the same size, which shows that one alone, or your own
  `placeholder={(show) => …}`.
- `consent="marketing"` asks for a purpose of your own, and `consent={false}` for none.
- The answers are also in the browser's `localStorage`, for all tabs. When one is taken back, no more events are sent, Google
  Analytics is told to be silent, and Tag Manager gets Google's `consent` update with `denied`. After a new
  yes to `analytics` that is `granted` for analytics only, and advertisements stay denied until the document is loaded again. **Tags of others in your
  container do not stop by themselves:** let them ask for consent there. Scripts that run and cookies stay: load the
  document again, and remove the cookies yourself.
- Whether this is enough for the law where you are is for you to find out. It was tested with stand-ins for Google.

### A page that opens over another

A link can open its page in a part of the page that is on screen, with an address of its own. Next.js does
it with parallel and intercepting routes. The page has a place with a name, and the link says which:

```rust
<Link href={format!("/photos/{}", photo.id)} into="modal"><Image … /></Link>
<Slot name="modal" />
```

The handler asks `rsc.slot() == Some("modal")` and renders the photo alone, for example in a dialog. After a
reload, or for a visitor who follows a link from elsewhere, it is `None`, and the photo has a page of its own.
The back button closes it. See [examples/gallery](examples/gallery), and [examples/teams](examples/teams) for content that
follows what others change.

## Errors

**Before the page is sent**, a failure is an ordinary Laravel error: its error page, with
details only when `APP_DEBUG=true`. Return `rsc.render(…).await?` for that.

**In a slow part**, the page is already on screen, so only that part is replaced. An
`ErrorBoundary` in a client component says by what, like `error.tsx` in Next.js:

```tsx
// resources/js/components/ReviewsError.tsx
import type { ReactNode } from 'react';
import { ErrorBoundary } from 'inertia-rsc/error-boundary';

export default function ReviewsError({ children }: { children: ReactNode }) {
  return (
    <ErrorBoundary fallback={({ error, retry }) => <button onClick={retry}>Try again ({error.digest})</button>}>
      {children}
    </ErrorBoundary>
  );
}
```

```rust
// an .rsx file
<ReviewsError>
    <Suspense fallback={<p>Loading reviews…</p>}><Reviews venue={venue} /></Suspense>
</ReviewsError>
```

- Without one, the `errorFallback` of `<Rsc>` takes the place of that whole content. It is
  an element or the same kind of function.
- Laravel's log has the failure with an id, and the browser gets that id as `error.digest`.
  Both name the component, its line in the `.rsx` file, and the async components around it: `no database, in Reviews (pages.rsx:42)`.
  Details reach the browser only while Vite's dev server runs. Then an `<Rsc>` without
  `errorFallback` shows them too.
- `retry` asks for the whole page again with `router.reload()`, so all its handlers run.
- `error` can also come from a client component in the boundary. It then has no `digest`.
- `fallback` is called, not rendered: for hooks such as `useEffect`, return a component of
  your own. Pass on `children` as they are. With elements written inside `ErrorBoundary`,
  each render of the component around it is a new try.
- Where Rust waits for everything (partial reloads, deferred props, `POST`), nothing has
  been sent yet, so a failing slow part is an ordinary Laravel error too.

**In an `.rsx` file**, a tag that is almost the name of a client component stops the build:

```text
resources/rsx/pages.rsx:7:9: there is no <FavoritButton>. Did you mean <FavoriteButton>? …
```

A server component with such a name needs its function in the same file, or in a `use` line
that names it; `use shared::*` is not enough.

## Server actions

Rust functions that the browser calls, as in Next.js. `#[action]` takes the place of
`'use server'`:

```rust
// src/notes.rs
use inertia_rsc::{action, ActionContext};
use laravel::prelude::*;

use crate::models::User;

/// Removes one note.
#[action]
pub async fn remove_note(cx: ActionContext, id: u32) -> laravel::Result<()> {
    let user = cx.extract::<Authenticated<User>>().await?;
    // ... may this user remove this note?
    Ok(())
}
```

```rust
// an .rsx file. `bind` with a text does not compile, because `id` is a number.
<form action={remove_note.bind(note.id)}><SubmitButton /></form>
<NoteForm save={add_note} />
```

> **Anyone can call an action with any arguments**, also when no page shows it. Bound
> arguments are visible and can be changed. Check permission and validate in each action.

**The TypeScript interface** is written from the Rust functions, one file for each Rust
module: `src/notes.rs` gives `resources/js/server/notes.ts`. A client component, or an
Inertia page without server components, can import from it:

```tsx
import { addNote, removeNote } from '../server/notes';

<button onClick={() => startTransition(() => removeNote(note.id))}>Remove</button>

// or take it as a prop from an .rsx file
export default function NoteForm({ save }: { save: typeof addNote }) { … }
```

A wrong call is an error in `tsc`. Structs that an action takes or returns need
`#[inertia_rsc::typescript]` above their `#[derive(...)]`. The files are written at the
first request after you start the app in development, and by this test, which also fails
in CI when you forgot to commit them. Put it in the crate that has the actions, under
`src`:

```rust
#[test]
fn the_typescript_interface_is_up_to_date() {
    inertia_rsc::check_typescript!();
}
```

Do not edit them, and keep them out of your formatter.

> **The middleware of a page does not protect the actions on it.** A call goes to the
> address of the page it is on, as in Next.js, but a caller can choose any page. The action
> runs after the `web` middleware that was added before `install!`, and before the page's
> own. Check in the action itself who is calling.

That middleware sees a call as a `GET` of the page. `inertia_rsc::is_action(&request)` tells
them apart, for example to refuse changes. If you changed Laravel's check for forged
requests, give it to `install!` too: `forgery = ...`. Give it one without `except`: an exception for a path such as
`hooks/*` would hold for a call of any action that is sent to a page there.

**Signing in and out** with Laravel's own accounts ([a whole app](examples/teams)):

```rust
let auth = cx.extract::<Auth<User>>().await?;
// A wrong password is a message for the form, and no error.
if let Err(errors) = FieldErrors::catch(auth.attempt(&form.email, &form.password).await)? {
    return Ok(FormState { errors: Some(errors) });
}
redirect(Redirect::intended(home, ())) // The page that the visitor had asked for, or that of the handler `home`.
```

To sign out: `auth.logout().await?`, then `cx.clear_history()?`, and `config.encrypt_history(true)` in the `configure` of your
Inertia middleware. Without those two, the back button still shows the pages of before for a moment. With two-factor sign-in,
`attempt` fails with Laravel's `TwoFactorRequired`: redirect to your page for the code yourself.

**A limit for each caller:** `cx.limit(Limit::per_minute(5)).await?` as the first line of an action, with Laravel's `Limit`. It
counts each user, and guests by their address, for this action. One more call fails with `error.status` 429. A
`Throttle` on a route does not do this, because the caller chooses the page. `FieldErrors::catch(cx.limit(…).await)?` makes it a
message for the field `limit` of a form instead.

There is no route to add. One request brings what the function returned, the page as it now
is, and the slow parts of that page.

- `useActionState`, `useFormStatus`, `useOptimistic`, `useTransition` and calling the function from an
  event handler work as in Next.js. The call is pending until the page is up to date.
  Calls run one at a time, in order.
- A `<form>` gives a `FormData`. For a form that shows the messages itself:

  ```rust
  #[inertia_rsc::typescript]
  #[derive(Default, Deserialize, Serialize)] // From serde.
  pub struct NoteState {
      errors: Option<FieldErrors>,
  }

  #[derive(Deserialize, Validate)] // `laravel::validation::Validate`
  #[validate(anyone)] // Who may send it. Without this line it does not compile.
  struct NewNote {
      #[validate(required, max_length(200))]
      text: String,
  }

  #[action]
  pub async fn add_note(_cx: ActionContext, _before: NoteState, form: FormData) -> laravel::Result<NoteState> {
      let note = match form.check::<NewNote>().await? { // Laravel's rules
          Ok(note) => note,
          Err(errors) => return Ok(NoteState { errors: Some(errors) }),
      };
      // FieldErrors::default().with("text", "…") is a message of your own.
      …
  }
  ```

  After its action React empties a form, also when there are messages. A controlled input keeps what was typed, as in
  [fields.tsx](examples/teams/resources/js/components/fields.tsx).

  `form.validate::<NewNote>().await?` fails instead, with an `ActionError` that has `status`
  and `errors`. `form.get("text")` is the text as it was typed, not trimmed by Laravel.
- After each action that succeeds the page is refreshed. Unlike in Next.js there is no
  `revalidatePath` to call. The call is pending until the slowest part of the page has
  arrived, so on a page with a slow part each button is slow. `cx.skip_refresh()` leaves
  the page as it is, for example after a search, and the call ends at once.
- The page that comes with the answer does not see cookies that the action has set, only
  the session.
- **Files:** a field of type `laravel::http::UploadedFile` in the struct that you give to
  `validate`, with rules such as `max_kilobytes(500)`. Laravel's limits for uploads apply.
- **Without JavaScript**, or before it has loaded, a form still works: the browser sends it,
  and then goes back to the page. What the function returned is not shown then. The messages of a
  `FieldErrors`, Laravel's and your own, are in the page's `errors` prop, so show those too, as
  [NoteForm.tsx](examples/venues/resources/js/components/guest-book/NoteForm.tsx) does. This needs
  Inertia's Node process. Buttons with `onClick` need JavaScript.
- `return inertia_rsc::redirect("/")` goes to another page. It starts that page anew,
  also when it is the same one. Return a value to keep what the visitor typed. A form that is still there after a redirect,
  because it is in a layout, the address was a download, or your app stopped the visit, keeps the state that it had, also
  its messages. For that, the state in Rust has the very type that the
  action returns: with an `Option<State>` for a `State`, it becomes `undefined`. When a part of the next page fails there, use this library's
  `ErrorBoundary` or `catchError` around it: with one of your own, the page can come ten seconds late. It also takes a `Redirect` of Laravel, without its `with`:
  `cx.flash("message", "Saved.")?` is for the next page. It is in Inertia's `usePage().flash`. Laravel's own `inertia::flash`
  does not work in an action.
- When the visitor is signed out by now, an action that needs a user makes the page load again. One for users sends them to
  your sign-in page, and from there back. On one for everyone, the action fails with `error.status` 401.
  A form in a layout that the sign-in page has too keeps its state. `useActionState` without a form gets `undefined` there.
  Do not take what a direct call returns then for a success: with a `FormData` it can be the argument before that.
- An action that fails is logged by Laravel. For a form, or a call inside a transition,
  `errorFallback` takes the place of the content, unless your component catches the
  error. A call straight from `onClick` must catch it itself, as in React.
- Whole numbers beyond 2^53, such as some ids, do not fit in JavaScript. Sending one is an
  error, in both directions. Use a `String`.
- In Rust an action is a constant. In a file that has or imports an action called `like`,
  `let like = …` does not compile. To use the same code from Rust, put it in a function
  of its own.
- After you move or rename an action, a page that was open before the update gets an
  `ActionError` with status 404 until it is loaded again.
- A page that is refreshed again and again, faster than its slow part takes, never shows
  a newer version of that part.
- See [actions.rs](examples/venues/src/actions.rs) and
  [guest_book.rsx](examples/venues/resources/rsx/guest_book.rsx).

### Pages that follow changes

Server content can be a [live prop](https://inertiajs.com/docs/v3/data-props/live-props) of Inertia: when Laravel
broadcasts an event, open pages that show the content fetch it again, and those in a hidden tab once the visitor looks
at them. What the visitor has typed stays, and after a lost connection the page catches up.

```rust
#[derive(Event)]
#[event(broadcast(private = "teams.{team_id}"))]
pub struct TeamChanged {
    pub team_id: i64,
}

async fn show(rsc: Rsc, Params(team_id): Params<i64>) -> laravel::Result<Page> {
    let content = rsc.render(pages::team(team_id)).await?;
    let changes = inertia::on(&TeamChanged { team_id })?;
    Ok(inertia::render("Team", props! { content => inertia::live(content, changes) }))
}

// For the actions. `to_others`: the page of who did it is brought up to date anyway.
async fn changed(team_id: i64) -> laravel::Result<()> {
    broadcast::event(TeamChanged { team_id }).to_others().await?;
    Ok(())
}
```

In `app.tsx`, give `createInertiaApp` the option `live: echo()`. Laravel's documentation on broadcasting has the rest: Echo,
the websocket server, who may listen to a channel, and the queue worker that sends the events, unless they say `immediately`.
Send no data in the event: someone who may not see the page any more
can still be listening, but the page itself asks again who is looking. `examples/teams` does all of this in `src/live.rs`.

When the visitor's own action was faster, an older answer is asked for again, not shown. After three requests the last
answer is shown, however fast actions come. After going back, what follows changes is asked for again too, and until
that is there the page shows what the browser's history has.

A page that is open in a `<Slot>` follows its own changes, as when it is open alone: a task in the team app does. When it is
gone, or no longer allowed, it closes, and only the page behind it is left. When the server fails or is too slow, or
has had too many requests, it stays as it was. `router.reload({ except: […] })` is for the page behind it only.

Inertia's `usePage().flash` is empty after such a change: a page that shows a message keeps it in its own state, as
`examples/teams/resources/js/pages/Show.tsx` does.

## Caching

`#[use_cache]` is Next.js's `'use cache'`, for a component or for a function that reads data.
The result is kept in Laravel's default cache store.

```rust
#[derive(serde::Serialize)]
struct ReviewsProps {
    film: i64,
}

#[use_cache]
async fn Reviews(props: ReviewsProps) -> laravel::Result<Node> {
    cache_tag(format!("film:{}", props.film));
    cache_life(CacheLife::HOURS);
    let reviews = data::reviews(props.film).await?;
    Ok(<ul>{reviews.iter().map(|review| <li key={review.id}>{&review.body}</li>)}</ul>)
}

#[action]
pub async fn add_review(_cx: ActionContext, film: i64, body: String) -> laravel::Result<()> {
    // … check who is calling, validate, and save …
    update_tag(&format!("film:{film}")).await
}
```

- **The arguments are the key.** So are the language, the address of the site, and the
  program: a new version of the app does not use what an older one has stored.
- **Pass in whatever else the result depends on**, above all who is signed in. Visitors with
  the same arguments get the same result. Many mistakes are found:
  - **Does not compile:** a `Session` as an argument, and in the function itself a call of
    `context::get`, `session::csrf_token`, `view::csp_nonce`, `Redirect::back` or
    `laravel::once`, when it is written with its module.
  - **An error:** the CSRF token in the result.
  - **Shown but not stored**, with one message in Laravel's log: a result with the CSP nonce in it,
    or a text from `laravel::context`, unless it was passed in.
  - **Not noticed:** what depends on a value that is *missing*, such as "Hello guest"; numbers and texts shorter than 8 characters from the context, values from
    `add_hidden`, whatever another function reads and changes before it is shown, and a field of an
    argument that serde skips or a model hides.
- Text that visitors type makes a new entry each time, so check it first or do not cache it.
  The same goes for tags. So does the name of the site that a request asks for: let your web
  server or Laravel accept only your own.
- **`children` are passed through**: they are not cached, and not part of the key. Derive
  `CacheProps` instead of `Serialize` for props with a field of type `Node`.
- **The first visitor waits for the whole component**, with the slow parts in it. Put a
  `<Suspense>` around it. Later visitors get it with the page, without the fallback. A failure is not kept.
- It gets the tags of everything cached that it uses. Without a `cache_life` it also gets the
  shortest time of those, and at most `CacheLife::DEFAULT`.

**How long**: `cache_life(10.minutes())` shows it until then. `CacheLife::SECONDS`, `MINUTES`,
`HOURS`, `DAYS`, `WEEKS` and `MAX` have the times of Next.js, and
`CacheLife::new(1.minute(), 1.hour())` has yours: after the first time it is still shown, but
made again in the background, as with Laravel's `cache::flexible`.

**Expire it with a tag**:

- **`update_tag`** expires everything with the tag. The page that is refreshed after the
  action waits for new data, so it shows the change.
- **`revalidate_tag`** is for what may be late: the next visitor still gets the old result, and
  the new one is made in the background meanwhile. It also works outside an action.

**When it helps**: when much data gives little content, or when making it is slow. Reading a
long table from the cache takes longer than rendering it from cached rows
([measured](docs/measurements.md#cached-components)): for that, cache the data.

`cached(key, tags, life, async || …)` does the same for data with a key you choose, for example
to `cache::forget` it. Everything that the data depends on belongs in the key.

Good to know:

- The `memory` store is separate in each server process, and a tag changed in one is not
  changed in another: use `database` or `redis` when there are more.
- With the `failover` store, a tag that changes while the main store is down is forgotten when
  it is back. Old data can then return, until its time is over.
- When its time is over, the next visitor waits for new data. If many visitors come at that
  moment, or after `update_tag`, each of them makes it, as with Laravel's `cache::remember`.
- Change a tag after a database transaction, not inside it. `laravel::db::after_commit` can
  do that. Otherwise another visitor may put the old data back. Do not use cached functions
  inside a transaction that has changed the data either.
- If the database has read replicas, read from the write connection inside a cached function.
  A replica may still have the old data just after an update.
- The clocks of an app's servers should agree. When a tag changes while a function runs that
  has not had this tag before, only the time tells that its result is old.
- With `cx.skip_refresh()`, pages that this browser has prefetched stay as they were too.

[examples/movies](examples/movies) uses all of this: [data.rs](examples/movies/src/data.rs) and
[pages.rsx](examples/movies/resources/rsx/pages.rsx).

### Options of `#[use_cache]`

- `#[use_cache(private)]` keeps a result for each visitor, by their session, so the function can use
  `laravel::context`. Next.js calls it `'use cache: private'`.
- `#[use_cache(store = "redis")]` keeps it in that store of Laravel's cache. Tags stay in the default one.
- `const BLOG: CacheLife = CacheLife::profile(…)` is a time of your own, with a name.

## Pages made once

Many pages are the same for everyone, except for a small part. `#[stored_page]` on a handler makes such a page
once and stores it. That is Next.js's static page, with `revalidate`, `generateStaticParams` and partial
prerendering:

```rust
#[stored_page]
async fn film(rsc: Rsc, Params(id): Params<u32>) -> laravel::Result<Page> {
    cache_life(CacheLife::HOURS);
    cache_tag(format!("film:{id}"));
    let content = rsc.render(films::film(data::film(id).await?)).await?;
    Ok(inertia::render("Show", props! { content => content }))
}
```

The next visitor gets it from Laravel's cache. The handler, the session and Node do not run.

**The page is made as for a guest.** It has nothing of the visitor who happens to be first: no cookies, no
session, and shared props such as `auth.user` as a guest has them. A part that depends on who is asking is a
component in a `<Suspense>`, and starts with `connection()`:

```rust
async fn MyRating(props: MyRatingProps) -> laravel::Result<Node> {
    let user = connection().await.extract::<Authenticated<User>>().await?;
    …
}
```

The stored page has the fallback there. The browser shows it, and at once asks for the visitor's own page, which has
that part and the visitor's shared props. What was on screen stays.

- **Rust cannot see that a component depends on the visitor or on the moment.** Without `connection()` it
  gets the data of a guest, for everyone. In Next.js that is found for you.
- A page without any `connection()` is never asked for again, so its shared props stay those of a guest. If your
  menu shows who is signed in, give such a page a part that calls it.
- **Do not put anything of the visitor in the request before the `web` middleware.** What a global middleware
  leaves in `request.extensions`, such as the user of an API key, is still there while the page is made, and the page is
  kept for everyone. The library cannot take it out: Laravel keeps its own values there too, and Rust does not list
  them. Middleware in the `web` group is fine.
- The page is always made as HTML or for Inertia. The handler cannot answer with JSON instead: `Accept` and
  `X-Requested-With` of the visitor are not passed on.
- `request.ip()` is `0.0.0.0` while it is made. Each language has a page of its own when a middleware outside `web`
  chooses the language. One in `web` runs later, as for a guest.
- The visitor's own page runs the handler, so what is slow in it is a `#[use_cache]` function.
- All other slow parts are waited for, and are in the page. One that fails, or an answer that is not 200, is not kept.
- It expires with `cache_life`, with the tags of the handler and of every cached function in it, and with
  `revalidate_path("/films/1")` or `revalidate_path("/films/{film}")`.
- These get a page of their own: an address with a query, a crawler, a page in a
  `<Slot>`, and the page after an action.
- While Vite's dev server runs nothing is stored, but the page is still made as for a guest.

**Before the first visitor:** `#[stored_page(paths = film_addresses)]` names an `async fn` that returns the addresses,
and `store_pages(&app)` in a command makes them. The cache must be one that the server shares: `database` or `redis`.
It asks for them at `APP_URL`, so that must be the address that visitors use, and in the app's own language.

**As files, for a host without a server:** `export_pages` writes the same pages into a new folder, with what is in `public`.
That is Next.js's `output: 'export'`. Write a command for it, build the scripts, and run it while Inertia's Node process runs:

```rust
#[command("site:export")]
pub async fn export(folder: String) -> laravel::Result<()> {
    let app = crate::configure().create(); // What `main` runs.
    app.boot().await?;
    inertia_rsc::export_pages(&app, &folder, &["/sitemap.xml", "/robots.txt"]).await?;
    Ok(())
}
```

- `/films/1` becomes `films/1.html`, and `films/1.json` for a visit by a link. The host must find `films/1.html` for the
  address `/films/1`, as many do. The page that your app shows for an unknown address becomes `404.html`.
  The visitor's address stays in the address bar, and `usePathname` gives it there. The HTML was made at `/404`, so do not let an attribute
  such as `className` depend on the address in that page: React corrects only text. An address in the last argument is the name of a
  file, so it cannot end in `/`, nor have another below it, such as `/feed` and `/feed/atom.xml`.
- The folder must be new or empty. All of `public` is copied, also what `public/storage` leads to. A route with parameters must name its pages with `paths`.
- **It is an error when a page needs the app:** a part calls `connection()`, or it has an action, more rows of a
  `LongList`, or an `<Image>` without a `loader`. Also when a part fails, the page has no server content, or Node does not run or cannot make its HTML. With
  `INERTIA_SSR=false` or `without_ssr()` pages have no HTML, and an `<Image>` is not noticed. A client component that asks the app for
  something is not found out, nor one that fails inside a `<Suspense>`: the file then has its fallback, and only Node's log has the error.
- **An address with a query gives the same file.** Client components can read the query, but `/films?page=2` of your own
  pagination shows the first page. Give each page an address, such as `/films/page/2`.
- A link with `into` opens the page itself, and not in its `<Slot>`. One to a page that was not written loads that
  address from the host.
- **For a host that has the site at a path,** such as `https://name.github.io/project/`, which is `basePath` in Next.js: put the
  routes in a group with that prefix, and start links, pictures of `public` and your other addresses with it. Nothing adds it for
  you, as Next.js does for a `<Link>`. `check_links!` finds a `<Link>` to a page without it, and nothing else. Set
  `ASSET_URL=/project` when you build the scripts and when you run the command, and write the files with:

  ```rust
  inertia_rsc::export_pages_under(&app, "/project", &folder, &["/project/sitemap.xml"]).await?;
  ```

  `/project/films/1` is then `films/1.html` in the folder. The app itself has `public` at its root, so read the prefix from a
  setting that is empty while you develop, as [examples/docs](examples/docs) does with `SITE_PATH`. Search engines read `robots.txt` only at the root of a host.
- [examples/docs](examples/docs) does this, and its tests open the files in a browser. No real host was tried.

**A page that must stay the same for everyone:** with `#[stored_page(static)]` it is an error when a part of it calls
`connection()`, and the error names the part. That is Next.js's `ensureStatic`. You see it in development and in tests of the
page (`APP_DEBUG=true`), and `store_pages` fails. In production it is only reported, and visitors get the page as usual.

**A CDN** may keep the page too with `#[stored_page(cdn)]`. It gets `s-maxage` and `stale-while-revalidate` from
`cache_life`. A page with a part for the visitor or with a CSP nonce still comes from the app.

- **Tell the CDN what has changed,** or it may show the old page for both times of `cache_life`: up to an hour with
  `CacheLife::MINUTES`. Once, where the app starts:

  ```rust
  .booted(async |_| {
      inertia_rsc::on_expire("Cache-Tag", |tags| async move { cloudflare::purge(tags).await }); // yours
      Ok(())
  })
  ```

  Pages for the CDN then name their tags in the header `Cache-Tag`, or in `Surrogate-Key` if you give that.
  `update_tag`, `revalidate_tag` and `revalidate_path` call your function with the same tags, and wait for it. When it fails,
  the error is reported and the action goes on. It was tested with a stand-in, not with a real CDN.
- The app must see the host and scheme of `APP_URL`. A page asked for with another is not for the CDN: anyone can send
  an `X-Forwarded-Host`, and the links in the page would follow it.
- The page may depend only on its address. Do not use this when a cookie or a header chooses the language.
- In an app with such a page, visits have `?_rsc=…` in their address, because the document and the JSON of a visit
  otherwise share one, and many CDNs do not look at `Vary`. Your app does not see it, but the logs of the CDN do.
- Have the CDN pass by who has the cookie `rsc_draft`.

**Draft mode:** after `draft_mode().await.enable()` in a handler, that visitor gets nothing from a cache.
Check there who it is. `draft_mode().await.is_enabled()` tells your queries to include drafts. It ends when the browser is closed, and after
a day.

## Pictures, Markdown and files for search engines

**Pictures.** `<Image>` asks for the size that the screen needs, as WebP where the browser knows it. Turn on the
feature `images` and add the route that makes them:

```rust
routing.routes(|route| Images::new().allow("https://cdn.example.com/films/").routes(route));
```

```rust
let poster = picture("posters/drama.jpg")?; // In `public`. It has the size and a blurred copy.
<Image src={&poster.src} width={poster.width} height={poster.height} alt="" placeholder="blur" blurDataURL={&poster.blur_data_url} />
```

A service can make the sizes instead: `imageLoader: 'resources/js/image-loader.ts'` in `vite.config.ts` names a file whose
default export is `({ src, width, quality }) => address`. In a client component, `loader` does it for one picture.

Without `allow` only files in `public` are used. Allow as little as you can: anyone can ask for those addresses.

**Pictures of markup.** With the feature `og`, `ImageResponse::new(<Card film={film} />).response().await` is a
picture for a link that is shared, without a browser. `style` is a text. It has the font Geist; give others, for example
one with emoji, to `.font(…)`.

**Markdown.** `resources/rsx/guide.mdx` is the module `guide` with the component `Content`. Client components and
`{expressions}` work in it. Headings have the ids that GitHub gives them, and `guide::HEADINGS` is a list of them for
"On this page". In `build.rs`, the `Compiler` has:

- `mdx_components("crate::mdx", ["h2"])` gives tags to components of yours, here `H2`. With `mdx_heading_ids()` those for
  headings get a prop `id`. One for `code` gets the text as `children`, and `className` for a whole block.
- `mdx_highlight()` gives code its colours while the app is built, with a class such as `hl-keyword` for each kind of
  word. The CSS is yours; [an example](examples/docs/resources/css/app.css).
- `mdx_links(|file, address| …)` says where a link leads, such as `/guides/a` for `a.mdx`. An `Err` stops the build and
  names the line. Links written as a tag, and addresses with a `{value}`, are not checked.

[examples/docs](examples/docs) uses all of it.

**For search engines,** a handler returns a `Sitemap`, a `SitemapIndex`, a `RobotsTxt` or a `WebManifest`.

**Fonts** are the option `fonts` of `laravel-vite-plugin`.

## What stays on the server

- **`Sealed<T>`** is an argument of an action that the visitor can neither read nor change. An action can then be
  written in the component that uses it, as in Next.js:

  ```rust
  #[action]
  async fn remove(cx: ActionContext, Sealed(id): Sealed<u32>) -> laravel::Result<()> { … }
  <form action={remove.bind(Sealed(note.id))}><button>Remove</button></form>
  ```

  It does not say who may do it: check that in the action. Two actions in one module need two names.
- **`Tainted<T>`** cannot be sent: a prop, a text or a struct with one does not compile. `reveal()` gives the value.
- **`on_request_error(|error, at| …)`** hears of each failure in a component or an action, with the route, the action
  and the id that the browser has. Call it in `booted`. It also hears, as `ErrorKind::FirstHtml`, when Inertia's Node process
  does not answer: pages then have no HTML until their scripts have run. Once each time it goes, and it is in the log too. When Node
  made a page and does not go on with its slow parts, for example because it was started again, only the log says so, and the browser draws them. If Node is somewhere
  else than at `127.0.0.1:13714`, say so with `node_at`: see "`ssr.tsx`" above.

## Limits

- An action that redirects takes a second request, for the new page. That page has its own route and middleware, and
  Laravel Rust 0.7 has no way to answer a second request from inside the first.
- An action can receive one `FormData`. A file must be in it.
- Safari shows nothing of a page that is still arriving until it has more than 200 letters, without spaces. On a page
  with less, the fallbacks and slow parts come when the whole page and its scripts are there. That is so for every page that streams.
  In development the browser's console says so for such a page.
- Without JavaScript, a call is accepted only with the `Sec-Fetch-Site` header. Browsers
  send it since 2023, and only over HTTPS or to `localhost`.
- Objects of an action with `#[serde(flatten)]`, a `tag`, another conversion of serde's or `#[ts(rename)]` are not
  compared with a type you write in the `.tsx` file. Nor are fields of a generic type, maps, tuples and more than six
  objects in each other. A field that serde sometimes leaves out counts as always there. Declare the prop as `typeof addNote` to use Rust's.
- Without JavaScript, a visitor sees the fallbacks, as in Next.js: a small script moves
  each part to its place. Crawlers are the exception.
- With several Node processes behind one address, slow
  parts may reach one that has not rendered the page. The browser then draws them itself, once the scripts have loaded.
  Inertia's `cluster: true` has no such problem.
- Vite's dev server prints a line `SSR slow parts` for each exchange about them.
- Do not show flash messages in server content: where a second request is needed, it no
  longer has them. Show them in the Inertia page.
- A "not found" from inside a `<Suspense>` comes after the page has started, so its status
  stays 200, as in Next.js.
- A slow part cannot change the session; the response has already started.
- A `<title>` outside `<Head>` is a build error, except in an SVG picture: it would not be
  updated on navigation. A title from Inertia's `<Head>` in a page is not in the first HTML,
  because Laravel gives its own precedence. One from `<Head>` in an `.rsx` file is.
- Server content must be a top-level page prop. Do not use `$rsc` as a key in your own
  props.

## Work on it

```sh
examples/venues/run.sh                          # real browser, built scripts; run this first
scripts/test.sh                                 # before you push, about 10 minutes; `full` for everything
cargo test --workspace                          # Rust
npm test                                        # the npm package
MODE=development examples/venues/run.sh         # real browser, Vite's dev server
tests/fresh-app/run.sh                          # a new app from the packages
tests/starter/run.sh                            # Laravel's own starter app, set up with `init`
tests/readme/run.sh                             # every command and block of code above, in a new app
tests/registry/run.sh                           # an app with 1.19.0 is set up and upgraded, from a registry on this computer
examples/movies/run.sh                          # the movie app, or with `serve` to try it
examples/teams/run.sh                           # accounts, teams, permissions, forms and a long list
examples/gallery/run.sh                         # navigation, pictures and stored pages
examples/docs/run.sh                            # these texts as a site with a search; `serve` to read it
SUITES=loads examples/venues/run.sh             # thousands of pages, also while Node is started again; about a minute
examples/venues/run.sh measure                  # the numbers in docs/measurements.md
node scripts/checks-can-fail.mjs teams          # without a piece of the code, does its check fail? No word: all, about 20 minutes on a fast Mac
tests/compare/run.sh                            # the same page in Next.js, on Node and on Bun
```

Plans and bugs are [issues](https://github.com/AhmedElBanna80/laravel-rsc/issues), and a sprint is a milestone. Changes come as
pull requests. GitHub runs the tests for each, and again after the merge. `loads` and `checks-can-fail.mjs` run there each week. On your own computer, `scripts/test.sh` runs the tests of Rust, npm and the extensions for VS Code and Zed, each example in Chromium,
and Laravel's starter app. `scripts/test.sh full` adds development mode, WebKit, Firefox, a new app from the packages, the commands of
this README, and an upgrade from a registry on your computer. With `post` it records the result on GitHub, for the commit it tested. `measure` and `tests/compare` run only by hand too.

## Licence

MIT, see [LICENSE](LICENSE). It contains parts of
[rust-rsc](https://github.com/jnsdnnls/rust-rsc) (MIT OR Apache-2.0), with their own notices.
