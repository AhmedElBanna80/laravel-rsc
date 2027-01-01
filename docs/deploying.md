# Putting an app on a server

An app is two programs that run side by side: yours, which Cargo makes, and Inertia's Node process, which makes the HTML of a first
visit. Visits by a link and actions need only the first one. This guide is about what the two need together. The rest is in Laravel's
own guide to deployment: the database, queue workers, the scheduler and Laravel Cloud.

## Build

```sh
npm ci
npx vite build && npx vite build --ssr
cargo build --release
```

Build both from the same files. Each page tells the browser which client components your program knows. Scripts from other files do not
fit: the browser then loads the page once more, and shows an error when that does not help.

**Node without `node_modules`.** By default the file for Node imports React and the others from `node_modules`, which the server
needs then. With `standalone` they are in the file, like `output: 'standalone'` in Next.js:

```ts
// vite.config.ts
inertiaRsc({ standalone: true }),
```

A package that cannot be in one file, such as one with a compiled program of its own, goes in Vite's `ssr.external`, and into
`node_modules` on the server.

## What goes on the server

| From | What for |
| --- | --- |
| `target/release/my-app` | Your program, with the compiled `.rsx` files |
| `public/` | Scripts, styles and pictures, with `public/build/` |
| `resources/views/` | The HTML around each page |
| `bootstrap/ssr/` | The file for Node. Your program also looks whether it is there |
| `lang/` | Only when your app is translated |
| `storage/` | An empty folder that your program can write to |

No `.rsx` file, no Rust and no `npm` are needed there. Start both programs in the folder that holds these:

```sh
NODE_ENV=production node bootstrap/ssr/app.js
./my-app
```

## Settings

| Setting | Value |
| --- | --- |
| `APP_KEY` | From `./my-app key:generate --show`. The same on all servers, or an action fails on a page that came from another one |
| `APP_ENV`, `APP_DEBUG` | `production` and `false` |
| `APP_URL` | The address that visitors use. In production your program answers no other host, with `400` |
| `INERTIA_SSR` | `true`, or no page has HTML before its scripts run |
| `NODE_ENV` | `production`, for Node. Otherwise React is several times slower |
| `SERVER_HOST` | `0.0.0.0` in a container. Otherwise only the computer itself reaches your program |
| `CACHE_STORE` | With several servers, a store that they share. Otherwise `revalidate_tag` and `revalidate_path` reach only the server that called them, because the default is the memory of each one |

Keep Node at `127.0.0.1`, as `init` writes it in `ssr.tsx`: whoever reaches its port can ask it for pages, and can stop it.

## How many Node processes

One Node process uses one core. `cluster: true` in `ssr.tsx` starts one for each core that Node sees, and each needs memory of its own: see
[the measurement](measurements.md#several-node-processes). For a small server leave it out. Each server has Node of its own: only
there can it go on with the slow parts of a page.

## When Node is gone

Pages still come. They have no HTML before their scripts run, so visitors see them later, and some search engines see nothing. Your
program says so in its log, and to `on_request_error`, once each time. So start Node again when it ends, and do not stop your program for it.

## Is it working?

- **Your program** answers `200` at the address that you give to `routing.health("/up")`. It does so for every host, so a load
  balancer can ask by IP address.
- **Node** answers at `http://127.0.0.1:13714/health`, from the server itself.
- **Both:** `npx inertia-rsc doctor --url https://example.com/` on your own computer says whether that page comes with HTML.

## In a container

[`deploy/`](https://github.com/AhmedElBanna80/laravel-rsc/tree/master/deploy) in this repository has a container file. Each week GitHub builds
an example with it and runs that example's browser checks against the container. Copy the folder next to your `Cargo.toml`, set `standalone: true`,
and add the health route. `my-app` is the `name` in your `Cargo.toml`:

```sh
docker build -f deploy/Dockerfile --build-arg BIN=my-app -t my-app .
docker run --rm my-app ./app key:generate --show
docker run -p 8000:8000 -e APP_KEY=base64:… -e APP_URL=http://localhost:8000 my-app
```

- In the image your program is called `app`. Another command takes its place: `docker run … my-app ./app migrate --force`.
- Both programs run in one container. `start.sh` starts Node again when it ends, and the container ends with your program.
- The image has no compiler, no source files and no `.env`. Give it its settings when it starts.
- `Cargo.lock` and `package-lock.json` must be there, as they decide which versions are built.
- What is written to `storage/` is gone with the container. Keep uploads elsewhere.

## Changing to a new version

1. Run the migrations.
2. Start the new version, and wait until it answers at `/up`.
3. Send new visitors to it.
4. Stop the old one with `SIGTERM`. It finishes the requests that it has, for up to 20 seconds (`SERVER_SHUTDOWN_TIMEOUT`). Give it longer
   than that before you force it: `docker stop` waits only 10 seconds unless you say `-t 30`.

Pages that are open meanwhile keep working. At their next visit they notice that the scripts are others, and the browser loads the page
in full. What was typed there is lost then. `#[use_cache]` and `#[stored_page]` do not use what an older version has stored.

## A proxy in front

- It must pass responses on as they come, or slow parts come late. nginx does so by itself for pages with slow parts, because they have the
  header `X-Accel-Buffering: no`.
- Tell Laravel which proxy it can trust (`trust_proxies`), so that it knows the visitor's address and uses `https`.
- For a CDN, see `#[stored_page(cdn)]` in [the README](../README.md).
