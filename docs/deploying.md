# Putting an app on a server

An app is two programs that run side by side: yours, which Cargo makes, and Inertia's Node process, which makes the HTML of a first
visit. Visits by a link and actions need only the first one.

There are two ways: by hand, as in the next chapters, or [in a container](#in-a-container), which does most of it for you. The
[settings](#settings) are the same. This guide is about what the two programs need together. Databases, queue workers, the scheduler and Laravel
Cloud are in Laravel's own guide to deployment.

## Build

```sh
npm ci
npm run build:ssr
cargo build --release
```

- Build on the same system and kind of processor as the server has. A program that was built on a Mac does not start on Linux.
- Build both from the same files. When your program and the scripts know different client components or props, the browser loads the page once
  more, and shows an error if that does not help. Other differences are not noticed.
- `VITE_…` settings are written into the scripts, so they must be there now. All others are read when your program starts.

**Node without `node_modules`.** Look for this line in `vite.config.ts`. Laravel's starter app has it:

```ts
export default defineConfig(({ isSsrBuild }) => ({
  ssr: isSsrBuild ? { noExternal: true } : undefined,
  // …
}));
```

With it, the file for Node holds React and all other packages, like `output: 'standalone'` in Next.js. Without it, the server needs `node_modules` too.
A package that cannot be in one file, such as one with a compiled program of its own, goes in `ssr.external`, and into `node_modules` on
the server.

## What goes on the server

Put these in one folder. No `.rsx` file, no Rust and no `npm` are needed there, only Node.

| From | To | What for |
| --- | --- | --- |
| `target/release/my-app` | `my-app` | Your program, with the compiled `.rsx` files. Its name is the `name` in your `Cargo.toml` |
| `public/` | the same | Scripts, styles and pictures, with `public/build/`. Not `public/hot`, which Vite's dev server writes: with it, pages ask for that server |
| `resources/views/` | the same | The HTML around each page |
| `bootstrap/ssr/` | the same | The file for Node. Your program also looks whether it is there |
| `lang/` | the same | Only when your app is translated |
| | `storage/` | An empty folder that your program can write to |

## Settings

Your program reads them from a file `.env` in that folder, or from its environment.

| Setting | Value |
| --- | --- |
| `APP_KEY` | From `./my-app key:generate --show`. The same on all servers, or an action fails on a page that came from another one |
| `APP_ENV`, `APP_DEBUG` | `production` and `false` |
| `APP_URL` | The address that visitors type, such as `https://example.com`. In production your program answers only this host and its subdomains, and others with `400`. More hosts: `trust_hosts`. Its list replaces this one, so name the host of `APP_URL` in it too |
| `INERTIA_SSR` | `true`, or no page has HTML before its scripts run |
| `SERVER_HOST`, `SERVER_PORT` | Where your program listens: `127.0.0.1` and `8000` if you say nothing. In a container `0.0.0.0`, or nobody outside it reaches your program |
| `CACHE_STORE` | With several servers, a store that they share. Otherwise `revalidate_tag` and `revalidate_path` reach only the server that called them, because the default is the memory of each one |
| `DATABASE_URL`, mail and others | As your app needs them |

Node needs one: `NODE_ENV=production`. It is not read from `.env`. Without it React is several times slower.

## Start

Create the tables first, if your app has a database: `./my-app migrate --force`. Then start each program in that folder, as a service
of its own, for example with systemd. The service starts it with the computer, and again when it ends.

```sh
NODE_ENV=production node bootstrap/ssr/app.js   # one service
./my-app                                        # the other
```

### HTTPS

Put a server for it in front, such as nginx or a load balancer, which passes requests on to port 8000:

- Tell Laravel to trust it, with `middleware.trust_proxies(…)` in `src/app.rs`. Then it knows the visitor's address and uses `https`.
- It must pass responses on as they come, or slow parts come late. nginx does so by itself for pages with slow parts, because they have the
  header `X-Accel-Buffering: no`.
- For a CDN, see `#[stored_page(cdn)]` in [the README](../README.md).

Keep Node at `127.0.0.1`, as `init` writes it in `ssr.tsx`: whoever reaches its port can ask it for pages, and can stop it.

### How many Node processes

One uses one core. `cluster: true` in `ssr.tsx` starts one for each core that Node sees, and each needs memory of
its own: see [the measurement](measurements.md#several-node-processes). For a small server leave it out. Each server has Node of its
own: only there can it go on with the slow parts of a page.

## Is it working?

- **Your program** answers `200` at `/up`, when `with_routing` in `src/app.rs` has `.health("/up")`, as in Laravel's starter app. It does so for
  every host, so a load balancer can ask by IP address. It says nothing about Node.
- **Node** answers at `http://127.0.0.1:13714/health`, from the server itself.
- **Both:** `npx inertia-rsc doctor --url https://example.com/` on your own computer says whether that page comes with HTML.

**When Node is gone,** pages still come. They have no HTML before their scripts run, so visitors see them later, and some search engines see
nothing. Your program says so in its log, and to `on_request_error`, once each time. Do not stop your program for it.

## In a container

[`deploy/`](https://github.com/AhmedElBanna80/laravel-rsc/tree/master/deploy) in this repository has a container file. Each week GitHub builds
two apps with it and looks at them in a browser: an example, and Laravel's starter app with this library.

1. Copy the folder `deploy/` next to your `Cargo.toml`. `check.sh` and `EGM.md` in it are only for this repository.
2. Look for the two lines that the container needs: `noExternal` ([above](#build)) and `.health("/up")` ([above](#is-it-working)). It asks exactly
   that address.
3. As long as the library is not published, its packages must be inside your app's folder. The container sees nothing else.
4. Build it. `my-app` after `BIN=` is the `name` in your `Cargo.toml`:

   ```sh
   docker build -f deploy/Dockerfile --build-arg BIN=my-app -t my-app .
   docker run --rm my-app ./app key:generate --show
   ```

5. Write your settings in a file, here `production.env`, and keep it out of the repository. `APP_ENV`, `APP_DEBUG`, `INERTIA_SSR`, `NODE_ENV` and
   `SERVER_HOST` are set already. Write the values without quotes: unlike in `.env`, Docker makes them part of the value. In this file,
   `localhost` is the container itself, not the computer with your database.
6. Create the tables, and start it:

   ```sh
   docker run --rm --env-file production.env my-app ./app migrate --force
   docker run -d --name my-app-1 --restart unless-stopped -p 127.0.0.1:8000:8000 --env-file production.env my-app
   ```

   Only this computer reaches the container now.
7. Put a server for [HTTPS](#https) in front of it, as without a container. If that runs on another computer, leave out `127.0.0.1:`, and let only
   that one reach the port.
   For `trust_proxies`, a proxy on this computer is not `127.0.0.1`: your program sees an address of Docker's network, often `172.17.0.1`.

To try it on your own computer, `APP_URL` is `http://localhost:8000`.

- In the image your program is called `app`. Both programs run in one container. `start.sh` starts Node again when it ends, and the
  container ends with your program.
- The image has no compiler, no source files and no `.env`. For `VITE_…` settings add an `ARG` for each above `npm run build:ssr` in the
  `Dockerfile`, and give them with `--build-arg`.
- `Cargo.lock` and `package-lock.json` decide which versions are built, so they must be there.
- What is written to `storage/` is gone with the container. Keep uploads and a SQLite database elsewhere.

## Changing to a new version

**With containers or several servers**, without a moment in which nobody answers:

1. Run the migrations. The old version still runs, so they must leave what it uses.
2. Start the new version beside the old one. A second container on the same computer needs a name and a port of its own, such as
   `--name my-app-2 -p 127.0.0.1:8001:8000`.
3. Wait until `docker ps` says `healthy`, so your program answers at `/up`. Then ask Node in the new container. It prints `200`:

   ```sh
   docker exec my-app-2 node -e "fetch('http://127.0.0.1:13714/health').then(({ status }) => console.log(status))"
   ```

4. Send new visitors to it: change the port in the server for HTTPS.
5. Stop the old one with `SIGTERM`. It finishes the requests that it has, for up to 20 seconds (`SERVER_SHUTDOWN_TIMEOUT`). Give it longer
   than that before you force it: `docker stop` waits only 10 seconds unless you say `-t 30`.

**On one server by hand**, both versions want the same two ports. Move the new program into the place of the old one
with `mv`, because Linux refuses to write into a program that runs. Replace the other files, run the migrations, and restart both services. Nobody
is answered for the moment in which your program restarts.

**Pages that are open meanwhile** keep working. When the scripts have changed, their next visit loads the page in full, and what was typed there is
lost. A component in `lazy` that such a page has not shown yet cannot be loaded, because its file is gone with the old version.
`#[use_cache]` and `#[stored_page]` do not use what an older version has stored.
