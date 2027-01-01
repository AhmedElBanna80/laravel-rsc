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

Put these in one folder. No `.rsx` file, no Rust and no `npm` are needed there, only Node, in a version that your `package.json` names under `engines`.

| From | To | What for |
| --- | --- | --- |
| `target/release/my-app` | `my-app` | Your program, with the compiled `.rsx` files. Its name is the `name` in your `Cargo.toml` |
| `public/` | the same | Scripts, styles and pictures, with `public/build/`. Not `public/hot`, which Vite's dev server writes: with it, pages ask for that server |
| `resources/views/` | the same | The HTML around each page |
| `bootstrap/ssr/` | the same | The file for Node. Your program also looks whether it is there |
| `lang/` | the same | Only when your app is translated |
| | `storage/` | A folder that your program can write to, with an empty folder `app` in it: a SQLite database is usually there |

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

Create the tables first, if your app has a database: `./my-app migrate --force`, as the user that the service has. Otherwise your program
cannot write to a SQLite database. Then start each program in that folder, as a service
of its own. The service starts it with the computer, and again when it ends. With systemd these are two files. The paths and the user are examples:

```ini
# /etc/systemd/system/my-app.service
[Unit]
After=network-online.target
Wants=network-online.target

[Service]
User=my-app
WorkingDirectory=/srv/my-app
ExecStart=/srv/my-app/my-app
Restart=always
TimeoutStopSec=30

[Install]
WantedBy=multi-user.target
```

The other one is `my-app-node.service`. It is the same, except for two lines: `ExecStart=/usr/bin/node bootstrap/ssr/app.js`, and
`Environment=NODE_ENV=production` below it. `systemctl enable --now my-app my-app-node` starts both. We have not tried these two files on a server.

### HTTPS

Put a server for it in front, such as nginx or a load balancer, which passes requests on to port 8000.
[`deploy/nginx.conf`](https://github.com/AhmedElBanna80/laravel-rsc/blob/master/deploy/nginx.conf) does so for nginx.

- It must pass on the host that the visitor asked for. nginx does not do so by itself, and then your program answers each page with `400`,
  while `/up` still works.
- It must say who the visitor is and that they came by `https`, and your program must trust it. In `src/app.rs`, with the address of that server:

  ```rust
  .with_middleware(|middleware, _| {
      middleware.trust_proxies(["127.0.0.1"]);
      middleware.trust_forwarded_headers(["X-Forwarded-For", "X-Forwarded-Proto"]);
  })
  ```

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
  every host, so a load balancer can ask by IP address. It says nothing about Node or the database.
- **Node** answers at `http://127.0.0.1:13714/health`, from the server itself.
- **Both:** `npx inertia-rsc doctor --url https://example.com/` on your own computer says whether that page comes with HTML.

**When Node is gone,** pages still come. They have no HTML before their scripts run, so visitors see them later, and some search engines see
nothing. Your program says so in its log, and to `on_request_error`, once each time, but not again within a minute. Do not stop your program for it.

## In a container

[`deploy/`](https://github.com/AhmedElBanna80/laravel-rsc/tree/master/deploy) in this repository has a container file. Each week GitHub builds
two apps with it and looks at them in a browser: an example, and Laravel's starter app with this library.

1. Copy the folder `deploy/` next to your `Cargo.toml`. `check.sh`, `proxied.mjs` and `EGM.md` in it are only for this repository.
2. Look for the two lines that the container needs: `noExternal` ([above](#build)) and `.health("/up")` ([above](#is-it-working)). It asks exactly
   that address.
3. As long as the library is not published, its packages must be inside your app's folder, and `Cargo.toml`, `package.json` and the lock files must name
   them there. The container sees nothing else.
4. Build it. `my-app` after `BIN=` is the `name` in your `Cargo.toml`:

   ```sh
   docker build -f deploy/Dockerfile --build-arg BIN=my-app -t my-app:1 .
   docker run --rm my-app:1 ./app key:generate --show
   ```

5. Write your settings in a file, here `production.env`, and keep it out of the repository. `APP_ENV`, `APP_DEBUG`, `INERTIA_SSR`, `NODE_ENV` and
   `SERVER_HOST` are set already. Write the values without quotes: unlike in `.env`, Docker makes them part of the value. In this file,
   `localhost` is the container itself, not the computer with your database.
6. Create the tables, and start it:

   ```sh
   docker run --rm --env-file production.env my-app:1 ./app migrate --force
   docker run -d --name my-app-1 --restart unless-stopped -p 127.0.0.1:8000:8000 --env-file production.env my-app:1
   ```

   Only this computer reaches the container now.
7. Put a server for [HTTPS](#https) in front of it, as without a container. If that runs on another computer, leave out `127.0.0.1:`, and let only
   that one reach the port.
   `trust_proxies` is in your program, so set it before you build. A proxy on this computer is not `127.0.0.1`: your program sees an address of Docker's network, which is in `172.16.0.0/12`
   unless you have changed that.

To try it on your own computer, `APP_URL` is `http://localhost:8000`.

- In the image your program is called `app`. Both programs run in one container. `start.sh` starts Node again when it ends, and the
  container ends with your program.
- The image has no compiler, no source files and no `.env`. For `VITE_…` settings add an `ARG` for each above `npm run build:ssr` in the
  `Dockerfile`, and give them with `--build-arg`.
- `Cargo.lock` and `package-lock.json` decide which versions are built, so they must be there.
- What is written in the container is gone with it, also uploads and a SQLite database. To keep `storage/`, make a folder with a folder `app` in it that
  the container's user, which has the number 1000, can write to. Add `-v /srv/my-app-storage:/app/storage` to both commands of step 6.
- A package in `ssr.external` is not in the image. Add a `COPY` for it to the last part of the `Dockerfile`.

## Changing to a new version

**With containers or several servers**, without a moment in which nobody answers:

1. Build the new version, in a container as `my-app:2`, and run its migrations. The old version still runs, so they must leave what it uses.
2. Start the new version beside the old one. A second container on the same computer needs a name and a port of its own, such as
   `--name my-app-2 -p 127.0.0.1:8001:8000`.
3. Wait until `docker ps` says `healthy`, so your program answers at `/up`. Then ask Node in the new container. It prints `200`:

   ```sh
   docker exec my-app-2 node -e "fetch('http://127.0.0.1:13714/health').then(({ status }) => console.log(status))"
   ```

4. Send new visitors to it, all at once: a page of one version asks the other for scripts that it does not have. On one computer, change the port in the server for HTTPS, and let it read its settings again, with `nginx -t && systemctl reload nginx`.
5. Stop the old one with `SIGTERM`. It finishes the requests that it has, for up to 20 seconds (`SERVER_SHUTDOWN_TIMEOUT`). Give it longer
   than that before you force it: `docker stop` waits only 10 seconds unless you say `-t 30`.

To go back, start the old image again and send visitors to it.

**On one server by hand**, both versions want the same two ports, so nobody is answered for some seconds:

1. Copy the new files to the server, into a folder of their own.
2. Stop both services, and queue workers if you have them.
3. In the app's folder, move the program, `public/`, `resources/`, `bootstrap/`, `lang/` and, if it is there, `node_modules/` away, and the new ones in. `.env` and `storage/` stay
   where they are, with what your app has written.
4. Run `./my-app migrate --force`, and start all of them.

To go back, do the same with the files that you moved away. What the migrations have changed stays changed, here and with containers.

**Pages that are open meanwhile** keep working. When the scripts have changed, their next visit loads the page in full, and what was typed there is
lost. A component in `lazy` that such a page has not shown yet cannot be loaded, because its file is gone with the old version.
`#[use_cache]` and `#[stored_page]` do not use what an older version has stored.
