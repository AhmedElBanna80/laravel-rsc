# inertia-rsc

React server components written in Rust, inside Inertia pages of a Laravel Rust app.
Version 0.1, not published. What comes next: [docs/ROADMAP.md](docs/ROADMAP.md).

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

## Limits of 0.1

- `<Suspense>` waits for its content; its fallback is never shown. Streaming is 0.2.
- No server actions (0.3). Inertia's forms work as usual.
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
cargo test --workspace                          # Rust
examples/venues/run.sh                          # real browser, built scripts
MODE=development examples/venues/run.sh         # real browser, Vite's dev server
```
