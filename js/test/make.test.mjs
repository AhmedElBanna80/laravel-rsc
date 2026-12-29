// `npx inertia-rsc make page Venue`. `starter` holds files of Laravel's own starter app (0.7.0, MIT).
import assert from 'node:assert/strict';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { init } from '../dist/init.js';
import { addModule, addRoute, makePage } from '../dist/make.js';

function app(t) {
  const root = mkdtempSync(join(tmpdir(), 'make-'));
  t.after(() => rmSync(root, { recursive: true }));
  cpSync(fileURLToPath(new URL('starter', import.meta.url)), root, { recursive: true });
  init(root, '1.10.0');
  return { root, read: (file) => readFileSync(join(root, file), 'utf8'), has: (file) => existsSync(join(root, file)) };
}

test('a page is made and has its route', (t) => {
  const { root, read } = app(t);
  assert.deepEqual(makePage(root, 'VenueReview'), {
    changed: ['resources/rsx/venue_review.rsx', 'src/http/handlers/venue_review.rs', 'resources/js/pages/VenueReview.tsx', 'src/http/handlers/mod.rs', 'src/routes/web.rs'],
    left: [],
    address: '/venue-review',
  });
  assert.match(read('resources/rsx/venue_review.rsx'), /pub fn page\(\) -> Node \{\n {4}<main>\n {8}<h1>Venue review<\/h1>/);
  assert.match(read('src/http/handlers/venue_review.rs'), /inertia_rsc::rsx_mod!\(venue_review\);[^]*inertia::render\("VenueReview"/);
  assert.match(read('resources/js/pages/VenueReview.tsx'), /export default function VenueReview\(\{ content \}: \{ content: ServerContent \}\)/);
  assert.equal(read('src/http/handlers/mod.rs'), 'pub mod venue_review;\npub mod welcome;\n');
  assert.equal(
    read('src/routes/web.rs'),
    `use laravel::prelude::*;

use crate::http::handlers::{venue_review, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/venue-review", venue_review::show);

    route.fallback(async || laravel::abort(404));
}
`,
  );
});

test('a second page joins the first', (t) => {
  const { root, read } = app(t);
  makePage(root, 'Venue');
  assert.deepEqual(makePage(root, 'About', '/about/us').left, []);
  assert.match(read('src/routes/web.rs'), /handlers::\{about, venue, welcome\};/);
  assert.match(read('src/routes/web.rs'), /\("\/venue", venue::show\);\n {4}route\.get\("\/about\/us", about::show\);\n\n {4}route\.fallback/);
});

test('nothing is overwritten, and nothing is half done', (t) => {
  const { root, read, has } = app(t);
  writeFileSync(join(root, 'resources/js/pages.txt'), '');
  const routes = read('src/routes/web.rs');
  writeFileSync(join(root, 'resources/rsx/venue.rsx'), 'mine');
  assert.throws(() => makePage(root, 'Venue'), /resources\/rsx\/venue\.rsx is already there/);
  mkdirSync(join(root, 'src/http/handlers/shop'));
  assert.throws(() => makePage(root, 'Shop'), /already has a module shop/);
  assert.throws(() => makePage(root, 'Welcome'), /already has a module welcome/);
  assert.throws(() => makePage(root, 'Home', '/'), /already has a route for \//);
  assert.throws(() => makePage(root, 'venue'), /starts with a capital/);
  assert.throws(() => makePage(root, '../Venue'), /starts with a capital/);
  assert.throws(() => makePage(root, 'Other', 'other"'), /--path/);
  assert.equal(read('resources/rsx/venue.rsx'), 'mine');
  assert.equal(read('src/routes/web.rs'), routes);
  assert.ok(!has('src/http/handlers/venue.rs') && !has('src/http/handlers/home.rs'));
});

test('an app without the library is told to set it up', (t) => {
  const { root, read } = app(t);
  writeFileSync(join(root, 'src/app.rs'), read('src/app.rs').replace('inertia_rsc::install!', 'other!'));
  assert.throws(() => makePage(root, 'Venue'), /npx inertia-rsc init/);
});

test('a word of Rust is no name for a module', (t) => {
  const { root, read } = app(t);
  assert.equal(makePage(root, 'Match').address, '/match');
  assert.match(read('src/http/handlers/mod.rs'), /^pub mod match_page;$/m);
  assert.match(read('src/routes/web.rs'), /route\.get\("\/match", match_page::show\)/);
});

test('a page of JavaScript, with the indentation of the app', (t) => {
  const { root, read } = app(t);
  writeFileSync(join(root, 'resources/js/app.jsx'), 'createInertiaApp({\n  setup,\n});\n');
  rmSync(join(root, 'resources/js/app.tsx'));
  makePage(root, 'Venue');
  assert.match(read('resources/js/pages/Venue.jsx'), /import \{ Rsc \} from[^]*Venue\(\{ content \}\) \{\n {2}return/);
});

test('modules stay in order, whatever is around them', () => {
  assert.equal(addModule('//! Handlers.\n\npub mod a;\nmod c;\n', 'b'), '//! Handlers.\n\npub mod a;\npub mod b;\nmod c;\n');
  assert.equal(addModule('pub mod a;\n\nfn help() {}\n', 'b'), 'pub mod a;\npub mod b;\n\nfn help() {}\n');
  assert.equal(addModule('//! All.\n\npub mod a;\n// The shop.\n#[cfg(feature = "shop")]\npub mod shop;\n', 'b'), '//! All.\n\npub mod a;\npub mod b;\n// The shop.\n#[cfg(feature = "shop")]\npub mod shop;\n');
  assert.equal(addModule('//! All.\npub mod c;\n', 'b'), '//! All.\npub mod b;\npub mod c;\n');
  assert.equal(addModule('', 'b'), 'pub mod b;\n');
  assert.equal(addModule('pub mod b;\n', 'b'), 'pub mod b;\n');
});

test('a route goes before the fallback and its comment, or at the end', () => {
  const routes = (body) => `use laravel::prelude::*;\n\npub fn routes(r: &mut Router) {\n${body}}\n`;
  const full = '    r.get("/b", crate::http::handlers::b::show);\n';
  assert.equal(addRoute(routes('    r.get("/", home);\n\n    // Last.\n    r.fallback(gone);\n'), '/b', 'b'), routes(`    r.get("/", home);\n${full}\n    // Last.\n    r.fallback(gone);\n`));
  assert.equal(addRoute(routes('    r.get("/", home);\n'), '/b', 'b'), routes(`    r.get("/", home);\n${full}`));
  const group = '    r.get("/", home);\n    r.prefix("/admin").group(|r| {\n        r.get("/", "a }");\n        r.fallback(gone);\n    });\n';
  assert.equal(addRoute(routes(group), '/b', 'b'), routes(`${group}${full}`));
  assert.equal(addRoute(routes(`${group}\n    r.fallback(gone);\n`), '/b', 'b'), routes(`${group}${full}\n    r.fallback(gone);\n`));
  assert.equal(addRoute('pub fn other() {}\n', '/b', 'b'), undefined);
});
