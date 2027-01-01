// Puts every block of code of the README into the app in the folder given as argument, as it is written
// there. A block that is only a part, such as one tag, gets around it what the README takes as known: `before` and
// `after`. `put` fills in what the README leaves out, `…`. A block that is not listed here is an error.
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const repository = new URL('../../', import.meta.url).pathname;
const readme = readFileSync(join(repository, 'README.md'), 'utf8');

const COMPONENTS = 'resources/js/components';
const rsx = (name) => `resources/rsx/readme/${name}.rsx`;
const REVIEWS = `use inertia_rsc::Node;

struct ReviewsProps { venue: i64 }
async fn Reviews(props: ReviewsProps) -> Node { <p>{props.venue}</p> }
`;

/** By their first line. */
const PLACES = {
  // Set up.
  '// resources/rsx/pages.rsx': { file: 'resources/rsx/pages.rsx' },
  'use inertia_rsc::Node;': { file: 'resources/rsx/venue.rsx' },
  "import { useState } from 'react';": { file: `${COMPONENTS}/FavoriteButton.tsx` },
  "import { Rsc, type ServerContent } from 'inertia-rsc';": { file: 'resources/js/pages/Venue.tsx' },
  'use inertia_rsc::Rsc;': { file: 'src/http/handlers/venue.rs' },
  'use inertia_rsc::check_links;': {
    file: 'src/readme/links.rs',
    before: 'use laravel::testing::prelude::*;\n',
    // The README has links to pages that this app does not have.
    put: { '::create)]\n': '::create)]\n#[should_panic(expected = "/photos/{} in ")]\n' },
  },
  'use inertia_rsc::testing;': {
    file: 'src/readme/actions.rs',
    before: 'use crate::notes::remove_note;\nuse laravel::testing::prelude::*;\n',
  },
  'pub async fn analytics() -> laravel::Result<Node> {': {
    file: rsx('consent'),
    before: 'use inertia_rsc::{connection, Consent, Node};\n',
  },
  'pub fn zoom() -> Node {': { file: rsx('zoom'), before: 'use inertia_rsc::Node;\n' },
  "import { expect, test } from '@playwright/test';": { file: 'tests/browser/venue.spec.ts' },
  '#[laravel::test]': { file: 'src/http/handlers/venue.rs', before: '#[cfg(test)]\nmod tests { use super::*;\n', after: '}' },
  '.with_middleware(|middleware, _| {': {
    file: 'src/readme/start.rs',
    before: `use inertia_rsc::Images;
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::http::middleware::{HandleInertiaRequests, example_middleware as RequireActiveAccount};

fn middleware() -> ApplicationBuilder { Application::configure()
`,
    after: '}',
  },
  'impl inertia::Middleware for HandleInertiaRequests {': { file: 'src/readme/node.rs', before: 'use laravel::inertia;\n\npub struct HandleInertiaRequests;\n' },
  "import inertiaRsc from 'inertia-rsc/vite';": { file: 'resources/js/readme/vite.ts' },

  // Files, links and attributes. Slow parts.
  '<Head>': { file: rsx('head'), before: 'use inertia_rsc::Node;\nuse crate::readme::data::Movie;\n\npub fn head(movie: &Movie) -> Node {', after: '}' },
  '<Suspense fallback={<p>Loading reviews…</p>}>': { file: rsx('slow'), before: `${REVIEWS}\npub fn slow(venue: i64) -> Node {`, after: '}' },
  'use inertia_rsc::{text_stream, Node};': { file: rsx('answer') },
  'pub fn dashboard(team: Team) -> Node {': { file: rsx('promise'), before: 'use inertia_rsc::Node;\nuse crate::readme::data::{self, Team};\n' },
  'export default function StatsChart({ stats }: { stats: Promise<Stats> }) {': {
    file: `${COMPONENTS}/StatsChart.tsx`,
    before: "import { use } from 'react';\n\ntype Stats = { revenue: number };\n",
    after: '  return <p>{revenue}</p>;\n}',
  },
  'async fn feed(rsc: Rsc, list: LongList<20>) -> laravel::Result<Page> {': {
    file: 'src/readme/list.rs',
    before: `use inertia_rsc::{LongList, Rsc};
use laravel::inertia::{self, props, Page};
use crate::models::{User as Post};
use crate::readme::list_rows as posts;
`,
  },
  '{more.map(|more| <Link href={more} whenVisible>Show more</Link>)}': {
    file: rsx('list_rows'),
    before: 'use inertia_rsc::Node;\nuse crate::models::User;\n\npub fn feed(rows: &[User], more: Option<String>) -> Node {\n<main>{rows.len()}',
    after: '</main>\n}',
  },
  '#[once_per_request]': {
    file: 'src/readme/request.rs',
    before: 'use inertia_rsc::once_per_request;\nuse crate::readme::data::{self as stats, Team};\n',
    put: { '{ … }': '{ Ok(Team { id: user }) }' },
  },
  'inertia_rsc::after(async move { stats::count_visit(venue).await }).await;': { file: 'src/readme/request.rs', before: 'async fn work(venue: i64) {', after: '}' },

  // Pages that appear at once. Moving around. Errors.
  "import { instant } from 'inertia-rsc/playwright';": { file: 'resources/js/readme/instant.ts', after: 'declare const page: any;\ndeclare const expect: any;' },
  "import { usePathname, useSearchParams, useParams, useRouter, useLinkStatus } from 'inertia-rsc/navigation';": {
    file: 'resources/js/readme/navigation.ts',
    after: 'export const all = [usePathname, useSearchParams, useParams, useRouter, useLinkStatus];',
  },
  'use inertia_rsc::{page_query, Rsc};': { file: 'src/readme/query.rs', before: 'use crate::readme::{data, films as pages};\n' },
  '<Link href={Search { page: search.page + 1, ..search.clone() }.href()}>Next</Link>': {
    file: rsx('films'),
    before: `use inertia_rsc::Node;
use crate::readme::{data::Movie, query::Search};

pub fn films(search: &Search, found: &[Movie]) -> Node {
<main>{found.len()}`,
    after: '</main>\n}',
  },
  "import { href, useRouter } from 'inertia-rsc/navigation';": { file: `${COMPONENTS}/GenreSelect.tsx` },
  "import { GoogleAnalytics, setConsent, useConsent } from 'inertia-rsc/third-parties';": { file: `${COMPONENTS}/Analytics.tsx` },
  '<Link href={format!("/photos/{}", photo.id)} into="modal"><Image … /></Link>': {
    file: rsx('modal'),
    before: 'use inertia_rsc::Node;\nuse crate::readme::data::Photo;\n\npub fn modal(photo: &Photo) -> Node {\n<main>',
    put: { '<Image … />': '<Image src="/a.jpg" width={10} height={10} alt="" />' },
    after: '</main>\n}',
  },
  '// resources/js/components/ReviewsError.tsx': { file: `${COMPONENTS}/ReviewsError.tsx` },
  '// an .rsx file': { file: rsx('errors'), before: `${REVIEWS}\npub fn errors(venue: i64) -> Node {`, after: '}' },

  'inertia_rsc::export_pages_under(&app, "/project", &folder, &["/project/sitemap.xml"]).await?;': {
    file: 'src/readme/export_under.rs',
    before: 'pub async fn export(app: laravel::Application, folder: String) -> laravel::Result<()> {',
    after: 'Ok(())\n}',
  },
  '#[command("site:export")]': { file: 'src/readme/export.rs', before: 'use laravel::console::command;\n' },

  // Server actions.
  '// src/notes.rs': {
    file: 'src/notes.rs',
    before: 'use inertia_rsc::{FieldErrors, FormData};\nuse laravel::validation::Validate;\nuse serde::{Deserialize, Serialize};\n',
  },
  '// an .rsx file. `bind` with a text does not compile, because `id` is a number.': {
    file: rsx('note'),
    before: 'use inertia_rsc::Node;\nuse crate::notes::{add_note, remove_note};\nuse crate::readme::data::Note;\n\npub fn note(note: &Note) -> Node {',
    put: { '<form ': '<main>\n<form ' },
    after: '</main>\n}',
  },
  "import { addNote, removeNote } from '../server/notes';": {
    file: `${COMPONENTS}/NoteForm.tsx`,
    before: "import { startTransition, useActionState } from 'react';\n\ndeclare const note: { id: number };\n",
    put: { '{ … }': '{\n  const [state, send] = useActionState(save, { errors: null });\n  return <form action={send}>{state.errors?.text}</form>;\n}' },
  },
  '#[test]': { file: 'src/notes.rs' },
  '#[inertia_rsc::typescript]': {
    file: 'src/notes.rs',
    put: { '    …\n': '    Ok(NoteState { errors: note.text.is_empty().then(FieldErrors::default) })\n' },
  },

  'let auth = cx.extract::<Auth<User>>().await?;': {
    file: 'src/readme/accounts.rs',
    before: `use inertia_rsc::{action, redirect, ActionContext, FieldErrors, FormData};
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::Redirect;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};
use crate::models::User;

#[inertia_rsc::typescript]
#[derive(Serialize, Deserialize)]
pub struct FormState { errors: Option<FieldErrors> }

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct SignIn { #[validate(required)] email: String, #[validate(required)] password: Password }

async fn home() -> &'static str { "" }

#[action]
pub async fn sign_in(cx: ActionContext, form: FormData) -> laravel::Result<FormState> {
    let form = form.validate::<SignIn>().await?;
`,
    after: '}',
  },

  // What stays on the server.
  '#[action]': {
    file: rsx('sealed'),
    before: 'use inertia_rsc::{action, ActionContext, Node, Sealed};\nuse crate::readme::data::Note;\n',
    put: { '{ … }': '{ let _ = (cx, id); Ok(()) }', '<form ': 'pub fn sealed(note: &Note) -> Node {\n<form ' },
    after: '}',
  },

  // Pages that follow changes.
  '#[derive(Event)]': {
    file: 'src/readme/live.rs',
    before: `use inertia_rsc::Rsc;
use laravel::broadcast;
use laravel::event::Event;
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;

mod pages {
    pub fn team(_team: i64) -> inertia_rsc::Node { inertia_rsc::Node::Empty }
}
`,
  },

  // Caching. Pages made once.
  '#[derive(serde::Serialize)]': {
    file: rsx('cached'),
    before: 'use inertia_rsc::{action, cache_life, cache_tag, update_tag, use_cache, ActionContext, CacheLife, Node};\nuse crate::readme::data;\n',
  },
  '#[stored_page]': {
    file: 'src/readme/stored.rs',
    before: `use inertia_rsc::{cache_life, cache_tag, stored_page, CacheLife, Rsc};
use laravel::inertia::{self, props, Page};
use laravel::prelude::*;
use crate::readme::{data, stored_parts as films};
`,
  },
  'async fn MyRating(props: MyRatingProps) -> laravel::Result<Node> {': {
    file: rsx('stored_parts'),
    before: `use inertia_rsc::{connection, Node};
use laravel::prelude::*;
use crate::models::User;
use crate::readme::data::Movie;

pub fn film(movie: Movie) -> Node { <h1>{movie.title}</h1> }

struct MyRatingProps { film: i64 }
`,
    put: { '    …\n': '    Ok(<p>{user.name.clone()}{props.film}</p>)\n' },
  },
  '.booted(async |_| {': {
    file: 'src/readme/start.rs',
    before: `mod cloudflare {
    pub async fn purge(_tags: Vec<String>) -> laravel::Result<()> { Ok(()) }
}

fn cdn() -> ApplicationBuilder { Application::configure()
`,
    after: '}',
  },

  // Pictures.
  'routing.routes(|route| Images::new().allow("https://cdn.example.com/films/").routes(route));': {
    file: 'src/readme/start.rs',
    before: 'fn pictures() -> ApplicationBuilder { Application::configure().with_routing(|routing, _| {',
    after: '}) }',
  },
  'let poster = picture("posters/drama.jpg")?; // In `public`. It has the size and a blurred copy.': {
    file: rsx('picture'),
    before: 'use inertia_rsc::{picture, Node};\n\npub fn poster() -> laravel::Result<Node> {',
    put: { '<Image ': 'Ok(<Image ' },
    after: ')\n}',
  },
};

/** What the README takes as known. */
const KNOWN = {
  'src/readme/mod.rs': `//! The blocks of code of the README.
#![allow(dead_code, unused, non_upper_case_globals)]
#[cfg(test)]
mod actions;
mod accounts;
#[cfg(test)]
mod links;
pub mod data;
mod export;
mod export_under;
mod list;
mod live;
mod node;
mod query;
mod request;
mod start;
mod stored;
inertia_rsc::rsx_mod!(pages);
${['head', 'slow', 'promise', 'modal', 'errors', 'note', 'sealed', 'cached', 'stored_parts', 'list_rows', 'picture', 'consent', 'films', 'zoom', 'answer'].map((name) => `inertia_rsc::rsx_mod!(readme::${name});`).join('\n')}
`,
  'src/readme/data.rs': `pub struct Movie { pub title: String, pub summary: String }
#[derive(Clone)]
pub struct Team { pub id: i64 }
#[derive(Clone)]
pub struct Stats { pub revenue: f64 }
pub struct Photo { pub id: i64 }
pub struct Note { pub id: u32 }
pub struct Review { pub id: i64, pub body: String }

pub async fn stats(_team: i64) -> Stats { Stats { revenue: 1.0 } }
pub async fn count_visit(_venue: i64) {}
pub async fn reviews(_film: i64) -> laravel::Result<Vec<Review>> { Ok(vec![]) }
pub async fn films(_genre: &str, _year: Option<u32>, _page: u32) -> laravel::Result<Vec<Movie>> { Ok(vec![]) }
pub async fn film(_id: u32) -> laravel::Result<Movie> { Ok(Movie { title: String::new(), summary: String::new() }) }
`,
  [`${COMPONENTS}/SubmitButton.tsx`]: 'export default function SubmitButton() {\n  return <button>Send</button>;\n}\n',
};

/** Every block of code: its language, its first line and its text without the indentation of a list. */
export function blocks() {
  return [...readme.matchAll(/^( *)```(\w+)\n([\s\S]*?)^\1```$/gm)].map(([, indent, language, text]) => {
    const code = text.replaceAll(new RegExp(`^${indent}`, 'gm'), '');
    return { language, code, first: code.split('\n')[0] };
  });
}

/** A piece of code in a sentence of the README. It is an error when it is not there any more. */
export function says(code) {
  if (!readme.replaceAll(/\s+/g, ' ').includes(code)) throw new Error(`The README no longer says ${code}`);
  return code;
}

function place(app) {
  const texts = { ...KNOWN };
  const used = new Set();
  for (const { language, code, first } of blocks()) {
    if (language === 'sh' || language === 'text') continue; // For run.sh.
    const place = PLACES[first];
    if (!place || used.has(place)) throw new Error(`Say in tests/readme/place.mjs where this block of the README belongs:\n${code}`);
    used.add(place);
    let text = code;
    for (const [from, to] of Object.entries(place.put ?? {})) {
      if (!text.includes(from)) throw new Error(`There is no ${from} in:\n${code}`);
      text = text.replace(from, () => to);
    }
    texts[place.file] = [texts[place.file], place.before, text.trimEnd(), place.after].filter(Boolean).join('\n') + '\n';
  }
  const old = Object.values(PLACES).find((one) => !used.has(one));
  if (old) throw new Error(`The README has no block any more for this place: ${JSON.stringify(old)}`);

  for (const [file, text] of Object.entries(texts)) {
    if (existsSync(join(app, file))) throw new Error(`${file} is already in the app.`);
    mkdirSync(dirname(join(app, file)), { recursive: true });
    writeFileSync(join(app, file), text);
  }
  // The sentences between the blocks.
  appendFileSync(join(app, 'src/http/handlers/mod.rs'), `${says('pub mod venue;')}\n`);
  const route = says('route.get("/venue", crate::http::handlers::venue::show);');
  const routes = join(app, 'src/routes/web.rs');
  writeFileSync(routes, readFileSync(routes, 'utf8').replace('    route.fallback', `    ${route}\n\n    route.fallback`));
  appendFileSync(join(app, 'src/lib.rs'), 'pub mod notes;\npub mod readme;\n');
  return used.size;
}

if (process.argv[1] === new URL(import.meta.url).pathname) {
  const [, , app, about] = process.argv;
  if (app === 'commands') {
    // The commands of the README, from the block that has this one.
    const found = blocks().filter(({ language, code }) => language === 'sh' && code.includes(about));
    if (found.length !== 1) throw new Error(`The README has ${found.length} blocks of commands with ${about}`);
    process.stdout.write(found[0].code);
  } else console.log(`${place(app)} blocks of the README are in the app.`);
}
