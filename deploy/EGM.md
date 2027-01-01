# deploy

## Overview

A container file for an app and its Node process, and the check that it works. Apps copy this folder; `check.sh` is only for this repository.
How to use it is in [docs/deploying.md](../docs/deploying.md).

## Interface

| File | What it is |
| --- | --- |
| `Dockerfile` | Builds the scripts and the program apart, and puts only what a server needs in the image. Arguments: `BIN`, and `APP` for an app in a folder |
| `Dockerfile.dockerignore` | What the build does not see, above all `.env`. Docker finds it by its name |
| `start.sh` | Runs both programs in the container |
| `check.sh` | Builds the gallery's container, looks at what is in it, and runs the gallery's browser checks against it. `SUITES` names only some |

## Invariants

- The file for Node holds its packages, by `noExternal: true` in the app's `vite.config.ts`: the image has no `node_modules`.
  [examples/gallery/vite.config.ts:`noExternal`]
- The app's own `build:ssr` builds the scripts. [deploy/Dockerfile:`build:ssr`; examples/gallery/package.json:`build:ssr`]
- Cargo decides by the time of a file whether to compile it again, and the cache is for all versions and apps of a computer. So the
  sources are always new to it. [deploy/Dockerfile:`touch`]
- The app answers at `/up`, or the container is never healthy. [deploy/Dockerfile:`HEALTHCHECK`; examples/gallery/src/main.rs:`/up`]
- The container ends when the app ends, with its status. When Node ends, it is started again. [deploy/start.sh:`STATUS`, `NODES`]
- On `SIGTERM` the app ends first, and Node after it: the last pages may need Node. [deploy/start.sh:`trap`]
- The program and the scripts come from the same files, or pages load twice. [deploy/Dockerfile:`COPY`]
- Nothing runs as root. [deploy/Dockerfile:`USER`]

## Side effects

- `check.sh` needs Docker and port 8000, makes the image and the container `inertia-rsc-check`, and removes the container, not the image.
  [deploy/check.sh:`NAME`]

## Verification

- Run: `deploy/check.sh` for the gallery, and `CONTAINER=1 tests/starter/run.sh` for Laravel's starter app, which has the folder as a
  stranger would. GitHub runs both each week, and for a change of the library, the gallery or this folder. [container.yml:`deploy/check.sh`, `tests/starter/run.sh`]
