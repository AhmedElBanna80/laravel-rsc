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

- The app's `vite.config.ts` has `standalone: true`: the image has no `node_modules`. [examples/gallery/vite.config.ts:`standalone`]
- The app answers at `/up`, or the container is never healthy. [deploy/Dockerfile:`HEALTHCHECK`; examples/gallery/src/main.rs:`/up`]
- The container ends when the app ends, with its status. When Node ends, it is started again. [deploy/start.sh:`STATUS`, `NODES`]
- On `SIGTERM` the app ends first, and Node after it: the last pages may need Node. [deploy/start.sh:`trap`]
- The program and the scripts come from the same files, or pages load twice. [deploy/Dockerfile:`COPY`]
- Nothing runs as root. [deploy/Dockerfile:`USER`]

## Side effects

- `check.sh` needs Docker and port 8000, makes the image and the container `inertia-rsc-check`, and removes the container, not the image.
  [deploy/check.sh:`NAME`]

## Verification

- Run: `deploy/check.sh`. GitHub runs it each week, and when something that it needs changes. [container.yml:`deploy/check.sh`]
