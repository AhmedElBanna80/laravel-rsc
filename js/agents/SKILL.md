---
name: server-components
description: Writes pages with React server components in Rust (`.rsx` files), server actions, client components and cached pages with the inertia-rsc library. Use when creating or editing files under resources/rsx/, functions marked `#[action]`, `#[use_cache]` or `#[stored_page]`, client components that take props from Rust, or when `cargo build` reports an error in an `.rsx` file.
---

# Server Components (inertia-rsc)

Read `node_modules/inertia-rsc/js/agents/guide.md` before you write any of this. It belongs to the installed version, has a whole page to copy from, and says what differs from Next.js.

For what is not in it, search `node_modules/inertia-rsc/README.md`.
