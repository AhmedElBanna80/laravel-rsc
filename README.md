# inertia-rsc

React server components written in Rust, inside Inertia pages of a Laravel Rust app.
Version 0.3, not published. What comes next: [docs/ROADMAP.md](docs/ROADMAP.md).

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

Needs Rust 1.99, laravel-rust 0.5.0, @inertiajs/react 3.12.0 and React 19.3.1.
[examples/venues](examples/venues) is a complete app.

1. **`Cargo.toml`**: `inertia-rsc` as a dependency and `inertia-rsc-build` as a build
   dependency.
2. **`build.rs`**. Each `.tsx` file in the client folder is a client component, named
   after the file.

   ```rust
   fn main() {
       inertia_rsc_build::Compiler::new("resources/rsx")
           .client_dir("resources/js/components")
           .run_or_exit();
   }
   ```
3. **Middleware**, before Inertia's:

   ```rust
   web.append(inertia_rsc::middleware!());
   web.append(inertia::middleware(HandleInertiaRequests));
   ```
4. **A handler**. A failure in the content shows Laravel's error page.

   ```rust
   inertia_rsc::rsx_mod!(pages);

   async fn show(rsc: Rsc) -> laravel::Result<Page> {
       let content = rsc.render(pages::venue_page("Kasteel")).await?;
       Ok(inertia::render("Venue", props! { content => content }))
   }
   ```
5. **The page**: `<Rsc content={content} />`, with an optional `errorFallback`.
6. **`app.tsx` and `ssr.tsx`**: register the client components, and call
   `mountWithServerContent` and `preloadServerContent`. See the example's
   [app.tsx](examples/venues/resources/js/app.tsx) and
   [ssr.tsx](examples/venues/resources/js/ssr.tsx).

Run Inertia's Node process with `NODE_ENV=production`.

## Slow parts

As in Next.js, the page is sent at once and each slow part follows when it is ready:

```rust
<Suspense fallback={<p>Loading reviews…</p>}>
    <Reviews venue={venue} />
</Suspense>
```

`Reviews` is an `async fn Reviews(props: ReviewsProps) -> Node`, or one that returns a
`Result`. Its props must be owned or `'static`, because it outlives the handler.
`{reviews(venue).await}` works too.

- **First visit:** one response, which stays open. The page can be used meanwhile.
- **Navigation:** the page appears with its fallbacks, then the browser makes a second
  request for the slow parts. The handler runs for both, so it must not change data. The
  first run starts the slow work and then cancels it.
- **`router.reload()`:** what is on screen stays until the new version is ready. If that
  fails, it stays and the error is reported.
- An async component without a `<Suspense>` around it makes the whole page wait.
- **Partial reloads, deferred props, `POST`:** wait for everything.
- A slow part that fails is reported to Laravel, and `errorFallback` takes the place of
  that `<Rsc>`. Failures outside `<Suspense>` show Laravel's error page.
- With a Content-Security-Policy, call `laravel::view::use_csp_nonce`: the inline scripts
  that carry the slow parts use that nonce.
- A proxy that buffers responses delays the slow parts. Middleware that compresses must
  come before `inertia_rsc::middleware!()`: it cannot add to a compressed page.
- In production, React cannot tell a slow part from a client component that failed in
  Node, so that failure is not reported. The development build does report it.

## Server actions

Rust functions that the browser calls, as in Next.js:

```rust
// src/notes.rs
use inertia_rsc::{ActionContext, FormData};

inertia_rsc::actions!(add_note, remove_note);

async fn remove_note(cx: ActionContext, id: u32) -> laravel::Result<()> {
    let user = cx.extract::<Authenticated<User>>().await?;
    // ... may this user remove this note?
    Ok(())
}
```

```rust
// a route, in the `web` group and outside any prefix
inertia_rsc::route_actions(route, [notes::action::ALL]);

// an .rsx file
use crate::notes::action;
<form action={action::remove_note.bind(note.id)}><SubmitButton /></form>
<NoteForm save={action::add_note} />
```

> **Anyone can call an action with any arguments**, also when no page shows it. Bound
> arguments are visible and can be changed. Check permission and validate in each action.

- `useActionState`, `useFormStatus`, `useTransition` and calling the function from an
  event handler work as in Next.js. The call is pending until the page is up to date.
- A `<form>` gives a `FormData`. `form.validate::<NewNote>(&cx).await` applies Laravel's
  rules. Return the messages, or use `?`: the call then fails with an `ActionError` that
  has `status` and `errors`.
- `return Err(inertia_rsc::redirect("/"))` goes to another page.
- An action that fails is logged by Laravel. In the browser `errorFallback` takes the
  place of the content, unless your component catches the error.
- See [actions.rs](examples/venues/src/actions.rs) and
  [guest_book.rsx](examples/venues/resources/rsx/guest_book.rsx).

## Limits of 0.3

- An action takes three requests: the call, the page, its slow parts (0.7). It needs
  JavaScript, and cannot receive files (0.7).
- Argument types are not compared with the `.tsx` file; wrong ones are refused when the
  call arrives (0.5).
- If a form in `.rsx` contains a client component that uses `useFormStatus` and is
  submitted before React has started, React reports a hydration mismatch and draws that
  component again. The action still runs once.

- Without JavaScript, a visitor sees the fallbacks (0.8).
- Do not show flash messages in server content: after a navigation, the second request no
  longer has them. Show them in the Inertia page.
- A slow part cannot change the session; the response has already started.
- Client components are registered by hand in both entry files (0.4), and their props
  are not checked (0.5).
- Set the title with Inertia's `<Head>` in the page. A `<title>` in `.rsx` is not
  updated on navigation, because Inertia manages the title. Laravel's `head::merge`
  works too, except for visits with `replace: true`, which Inertia does not apply it to.
- Server content must be a top-level page prop. Do not use `$rsc` as a key in your own
  props.
- A plain `<a>` in `.rsx` reloads the page. Wrap Inertia's `Link` in a client component.
- `.rsx` files and client components cannot be in subfolders.

## Work on it

```sh
examples/venues/run.sh                          # real browser, built scripts; run this first
cargo test --workspace                          # Rust
npm test                                        # the npm package
MODE=development examples/venues/run.sh         # real browser, Vite's dev server
```
