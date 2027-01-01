# inertia-rsc: a guide for coding agents

React server components written in Rust, inside Inertia pages of a Laravel Rust app. Inertia itself is unchanged:
pages without server components stay as they are. More about everything here: `node_modules/inertia-rsc/README.md`.
Its links to `docs` and `examples` are to files in the library's repository, which are not in the package.

## Where things go

| What | Where |
|---|---|
| Markup, rendered in Rust | `resources/rsx/<name>.rsx`, loaded by `inertia_rsc::rsx_mod!(<name>);` in a `.rs` file |
| Client components | `resources/js/components/<Name>.tsx`, or the `clientDir` in `vite.config.ts` |
| Inertia page | `resources/js/pages/<Name>.tsx`, with one `<Rsc>` |
| Handler and route | as for any page |
| Actions | any `.rs` file under `src`, or an `.rsx` file |
| **Never edit:** | `resources/js/client-props.json` and `resources/js/server/**`. They are written for you. Commit them. |

`npx inertia-rsc make page Profile` makes the markup, handler, Inertia page and route of a new page. Start with it.
`--path /users/{id}` gives it another address.

## A whole page

The files of a page where someone changes their name. The markup:

```rust
// resources/rsx/profile.rsx
use inertia_rsc::Node;

use crate::actions::rename;
use crate::models::User;

pub fn page(user: &User) -> Node {
    <main>
        <Head><title>Your profile</title></Head>
        <h1>{&user.name}</h1>
        <RenameForm save={rename} name={&user.name} />
        <Suspense fallback={<p>Loading…</p>}>
            <Newest except={user.id} />
        </Suspense>
    </main>
}

struct NewestProps {
    except: u64,
}

async fn Newest(NewestProps { except }: NewestProps) -> laravel::Result<Node> {
    let users = User::query().latest(User::created_at).limit(5).get().await?;
    Ok(<ul>
        {users.iter().filter(|user| user.id != except).map(|user| <li key={user.id}>
            {&user.name}
        </li>)}
    </ul>)
}
```

The handler, with `route.get("/profile", profile::show);` in the routes:

```rust
// src/http/handlers/profile.rs
use inertia_rsc::Rsc;
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::User;

inertia_rsc::rsx_mod!(profile);

pub async fn show(rsc: Rsc, Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let content = rsc.render(profile::page(&user)).await?;
    Ok(inertia::render("Profile", props! { content => content }))
}
```

The action, with its test. `src/lib.rs` has `pub mod actions;`:

```rust
// src/actions.rs
use inertia_rsc::{ActionContext, FieldErrors, FormData, action};
use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// What a form gets back.
#[inertia_rsc::typescript]
#[derive(Serialize, Deserialize)]
pub struct FormState {
    pub errors: Option<FieldErrors>,
}

#[derive(Deserialize, Validate)]
#[validate(anyone)] // Who may send it is checked in the action.
struct Rename {
    #[validate(required, max_length(60))]
    name: String,
}

#[action]
pub async fn rename(cx: ActionContext, _before: FormState, form: FormData) -> laravel::Result<FormState> {
    let Authenticated(mut user) = cx.extract::<Authenticated<User>>().await?;
    let form = match form.check::<Rename>().await? {
        Ok(form) => form,
        Err(errors) => {
            return Ok(FormState { errors: Some(errors) });
        }
    };
    update!(user { name: form.name }).await?;
    cx.flash("message", "Your name is changed.")?;
    Ok(FormState { errors: None })
}

#[cfg(test)]
mod tests {
    use inertia_rsc::testing;
    use laravel::testing::prelude::*;

    use super::{FormState, rename};

    #[test]
    fn the_typescript_interface_is_up_to_date() {
        inertia_rsc::check_typescript!();
    }

    #[laravel::test(app = crate::testing::create)]
    async fn a_guest_has_no_name_to_change(app: Application) {
        let before = FormState { errors: None };
        let form = [("name", "Robin")];
        let response = testing::submit(&app, "/profile", rename.bind(before), form).await;
        response.assert_unauthorized();
    }
}
```

The client component:

```tsx
// resources/js/components/RenameForm.tsx
import { usePage } from '@inertiajs/react';
import { useActionState, useState } from 'react';

import type { rename } from '../server/actions';

export default function RenameForm({ save, name }: { save: typeof rename; name: string }) {
    const [state, submit, pending] = useActionState(save, { errors: null });
    const { errors } = usePage().props; // The same messages, for a form sent before the scripts have loaded.
    const message = state.errors?.name?.[0] ?? errors.name;
    const [text, setText] = useState(name); // React empties a form after its action. This keeps what was typed.
    return (
        <form action={submit}>
            <input name="name" aria-label="Your name" value={text} onChange={(event) => setText(event.target.value)} />
            <button disabled={pending}>Save</button>
            {message && <p role="alert">{message}</p>}
        </form>
    );
}
```

And the Inertia page:

```tsx
// resources/js/pages/Profile.tsx
import { usePage } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';

export default function Profile({ content }: { content: ServerContent }) {
    const { message } = usePage().flash;
    return (
        <>
            {typeof message === 'string' && <p role="status">{message}</p>}
            <Rsc content={content} />
        </>
    );
}
```

## After writing the files

Rust needs a list of the client components, and those need the TypeScript of your actions. While Vite's dev server runs
that happens by itself. Without it, after a new action or a new client component:

1. `npx inertia-rsc props` writes `client-props.json`. It may complain that `../server/actions` does not exist yet.
2. `cargo test typescript` writes `resources/js/server/*.ts`, and fails when something changed.
3. `npx inertia-rsc props` again. Now it must be content.

Then check it all: `npx inertia-rsc props --check`, `npx inertia-rsc fmt`, `cargo test`, `cargo clippy --all-targets`,
`npm run types:check` and `npm run build:ssr`. `cargo check` alone does not compare the objects of an action, or
the names of an enum in a prop, with the `.tsx` file; `cargo build` does. When a page does not arrive as it should:
`npx inertia-rsc doctor --url http://localhost:8000/profile`.

## Markup in Rust

- Between `{` and `}` is Rust, not JavaScript: `if … { <a/> } else { <></> }`, `.iter().map(|x| <li key={x.id}>…</li>)`.
  There is no `&&`. An `Option` of markup shows nothing for `None`.
- A server component is a function with a capital letter that takes one struct of props, `Card(props: CardProps)`. It is in the same file,
  or a `use` line names it. A function in lower case is called: `{card(&film)}`.
- Attributes have React's names: `className`, `htmlFor`. `style` is as in React.
- There are no hooks and no `onClick` in `.rsx` files. Those go in a client component.
- `<Head>`, `<Link>`, `<Form>`, `<Image>`, `<Suspense>` need no import.
- An async component in a `<Suspense>` outlives the handler: give it owned values, `film={film.id}` and not `film={&film}`.
- Return `laravel::Result<Node>` and use `?`. `Err(laravel::abort(404))` is a page "not found", when it is not in a
  `<Suspense>`.

## Client components

- One component in each file, as the default export, named as the file. Helpers and hooks go in files in lower case, or
  outside the folder.
- The types of its props in the `.tsx` file decide what Rust may pass. Do not use `any` there: then nothing is checked.
- Pass a struct whole: only the fields that the `.tsx` file declares are sent. `postal_code` is `postalCode` there.
- They can take server markup as `children`.

## Long lists

The next rows come while the visitor scrolls. In the handler, with Laravel's pagination:

- An argument `list: LongList<20>`, from `inertia_rsc`. Read `.simple_paginate(list.rows()).page(1)`.
- Give the markup `list.more(tasks.has_more_pages())`, an `Option<String>`, and write after the rows:
  `{more.map(|more| <Link href={more} whenVisible>Show more</Link>)}`

## Answers of a language model

An answer is shown while it is written: `{text_stream(agent.prompt(question).stream())}` in an async
component inside a `<Suspense>`, with the feature `ai` of `inertia-rsc`. Put a client component with an `ErrorBoundary` around
it: an error in the middle takes the whole answer away.

- A reload, going back and an action on that page ask the model again. Keep the answer when `Event::Finished` passes through
  the stream with the `finish_reason` `Stop`: with another one it was cut off. `on_finish` does not run here.
- Closing the tab stops the model, and so does leaving a page that came with a visit. A first visit goes on until its document
  is closed.
- Put a `Throttle` on the route, and after it one with `.global()`, in this order: otherwise one visitor uses up what is for
  everyone. Give the agent a `max_tokens`, and links to the page no `prefetch`.

## Actions

- **Anyone can call an action with any arguments**, also when no page shows it. Check in each action who asks and what they
  may do. The middleware of a page does not protect its actions.
- Bound arguments, `rename.bind(user.id)`, are visible and can be changed. `Sealed(id)` cannot, but still check who asks.
- The page is refreshed after each action that succeeds. There is nothing like `revalidatePath` to call for that.
- Go elsewhere with `return inertia_rsc::redirect("/films")`.
- A message for the next page is `cx.flash(…)`. `laravel::inertia::flash` does not work in an action.
- For a wrong password: `FieldErrors::catch(auth.attempt(&email, &password).await)?`.
- Limit what can be tried again and again: `cx.limit(Limit::per_minute(5)).await`. With `?` the call fails with status 429,
  and an `ErrorBoundary` or `errorFallback` takes the place of the form. With `FieldErrors::catch(…)?` around it there is a
  message for the field `limit`, for your form to show. After the validation it counts only what was valid.
- After an action React empties the form, also when there are messages: see `RenameForm` above. In a form that is to be
  empty after it was sent, return what was typed together with the messages, for `defaultValue`.
- An action is a constant in Rust, so no variable in that module can have its name.

## Caching

- `#[use_cache]` on an async component or function. **Its arguments are the key**, so pass in whatever the result depends
  on, above all who is signed in. Name it with `cache_tag(format!("film:{id}"))`, and after a change call
  `update_tag("film:1").await?` in the action. How long: `cache_life(CacheLife::HOURS)`, or 15 minutes without it.
  `CacheLife::MAX` is the longest, 30 days.
- A cached component in a `<Suspense>` comes with the page once it is in the cache, without its fallback. A test that looks
  for the fallback needs a cache of its own.
- `#[stored_page]` on a handler keeps a whole page, made as for a guest. A part that depends on the visitor is in a
  `<Suspense>` and starts with `connection().await`. Without that everyone sees a guest's.
- `export_pages` in a command writes those pages as files, for a host without a server. They need server content, and can have no action, no
  `connection()`, no `LongList` with more rows, and no `<Image>` without a `loader`. A query changes nothing on the server
  there, and `into` opens the whole page. For a host that has the site at `/project/`: `export_pages_under`, with that prefix on the
  routes, in each link, and in `ASSET_URL`.
- `#[once_per_request]` reads once for all components of one request. Prefer it to `#[laravel::once]`.
- Do not cache before it is slow.

## Tests

- A page or component, without a browser: `let page = inertia_rsc::testing::show(profile::page(&user)).await?;`, then
  `page.assert_see("…")` and `page.find("RenameForm").prop("name")`. `page.at_first()` is the page with its fallbacks.
- An action: `testing::submit` for one with `FormData`, as above, and `testing::action(&app, "/profile", remove.bind(7))` for
  others. `testing::answer(&response).result` is what it returned, as JSON.
- Start Inertia's Node process with `NODE_ENV=production`, except for development with Vite.

## Not as in Next.js

- No `'use client'` and `'use server'`: the folder and `#[action]` say it. No files in `app/`: routes are Laravel's.
- Client components cannot import server components; those are Rust.
- Reading `cookies()` or `headers()` is Laravel's own way, in the handler or with `connection()`.
- Packages from npm work in client components only.
