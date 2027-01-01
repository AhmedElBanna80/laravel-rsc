# Measurements

## Against an ordinary Inertia page

The same table twice, with the same HTML: as a server component
([table.rsx](../examples/venues/resources/rsx/table.rsx)), and as an ordinary Inertia page
that gets the rows as a prop
([MeasureInertia.tsx](../examples/venues/resources/js/pages/MeasureInertia.tsx)). Each row
has one client component, a button. There are no slow parts.

Version 0.9 on an Apple M1 Pro, everything on one machine, optimized Rust and scripts,
Inertia's Node process running. Times are the middle of 21 runs and leave out the
network. Sizes are compressed with gzip. Measure again with `examples/venues/run.sh measure`.

**10 rows**

| What | Inertia | With server components |
|---|---|---|
| First visit: document (compressed) | 3.9 kB (1.1 kB) | 7.7 kB (1.3 kB) |
| First visit: until the document has arrived | 1.2 ms | 1.2 ms |
| First visit: until React has taken over | 11.7 ms | 12.6 ms |
| Navigation: answer (compressed) | 1.0 kB (0.4 kB) | 4.6 kB (0.7 kB) |
| Navigation: until the answer has arrived | 0.3 ms | 0.4 ms |
| Navigation: from click to the new rows | 3.0 ms | 3.9 ms |

**1000 rows**

| What | Inertia | With server components |
|---|---|---|
| First visit: document (compressed) | 303.1 kB (26.8 kB) | 652.3 kB (36.0 kB) |
| First visit: until the document has arrived | 10.9 ms | 20.5 ms |
| First visit: until React has taken over | 63.9 ms | 93.4 ms |
| Navigation: answer (compressed) | 81.3 kB (11.0 kB) | 413.5 kB (20.9 kB) |
| Navigation: until the answer has arrived | 0.9 ms | 3.3 ms |
| Navigation: from click to the new rows | 10.0 ms | 19.1 ms |

**Scripts of an app with only this page, compressed**

| Inertia | With server components |
|---|---|
| 109.9 kB | 122.7 kB |

### What this says

- **For a page of rows, a server component sends more, not less.** It sends the finished
  elements of each row, where Inertia sends the bare values. Compression hides part of
  that: the compressed answer to a navigation is about 1.7 to 1.9 times as large here.
- **It also takes longer when there are many rows.** With 10 rows there is no difference
  that a visitor could notice.
- **The library adds about 13 kB of compressed scripts** to an app, once.

## Against Next.js

The same table in Next.js 16.5.3 ([its page](../tests/compare/next/app/measure/page.tsx)), on Node 24.14 and on Bun 1.4.2.
Version 1.10 on the same computer, which also asks the questions. "One at a time" is the middle of 101 answers;
"answers a second" is with 16 open connections for 4 seconds, over HTTP/1.1. Neither side compresses its answers while
time is measured. Sizes in brackets are compressed with gzip. Next.js renders the page for each
request here too. Measure again with `tests/compare/run.sh`.

**10 rows**

| What | This library | Next.js on Node | Next.js on Bun |
|---|---|---|---|
| First visit: size | 7.7 kB (1.4 kB) | 11.0 kB (2.3 kB) | 11.0 kB (2.3 kB) |
| First visit: one at a time | 1.1 ms | 2.2 ms | 2.1 ms |
| First visit: answers a second | 4,401 | 974 | 1,430 |
| Navigation: size | 4.6 kB (0.7 kB) | 6.3 kB (1.6 kB) | 6.3 kB (1.6 kB) |
| Navigation: one at a time | 0.4 ms | 1.0 ms | 0.9 ms |
| Navigation: answers a second | 19,551 | 1,969 | 3,049 |

**1000 rows**

| What | This library | Next.js on Node | Next.js on Bun |
|---|---|---|---|
| First visit: size | 652.3 kB (36.0 kB) | 601.6 kB (43.3 kB) | 601.6 kB (43.3 kB) |
| First visit: one at a time | 19.7 ms | 20.6 ms | 14.7 ms |
| First visit: answers a second | 64 | 36 | 60 |
| Navigation: size | 413.5 kB (20.9 kB) | 317.6 kB (24.6 kB) | 317.6 kB (24.6 kB) |
| Navigation: one at a time | 3.5 ms | 9.3 ms | 6.5 ms |
| Navigation: answers a second | 1,132 | 73 | 122 |

**Memory of the server**, Rust and Node together

| What | This library | Next.js on Node | Next.js on Bun |
|---|---|---|---|
| Just started | 93 MB | 53 MB | 40 MB |
| After all this | 521 MB | 471 MB | 194 MB |

- **Navigation is where Rust helps:** about 2.5 times as fast as Next.js on Node for one visitor, and 10 to
  15 times as many answers. On Bun it is about 2 and 6 to 9 times.
- **A large first visit is no faster.** React made the HTML in one Node process here too, and that takes
  almost all of the time. Next.js on Bun was faster for it. `#[stored_page]` makes such a page once.
- **It is not a comparison of equal work.** Rust uses all eight cores, and Next.js was started once, on one. With a
  process for each core it would answer more, with more memory. Two runs differed by up to a fifth.
- An earlier version of this page said 4 to 5 times. Next.js was compressing its answers then, and this library was not.
- Bun for this library's own Node process was not tried.

**It also found a defect.** Node kept each page for ten seconds after it was sent, and used 1.4 GB in this
measurement. Since 1.10 it lets go at once.

### Several Node processes

Version 1.16 with Inertia's `cluster: true`, on the same page and computer with eight cores. Both were measured twice, in turn, while
other programs used about three of the cores. 16 visitors at once, who ask from the same computer.

| What | One process | Eight and the one that starts them |
|---|---|---|
| 1000 rows, first visit: one at a time | 18.2 and 18.9 ms | 17.7 and 18.2 ms |
| 1000 rows, first visit: answers a second | 75 and 75 | 297 and 272 |
| 10 rows, first visit: answers a second | 4,867 and 4,734 | 5,550 and 5,398 |
| Memory of Node after that | 462 and 590 MB | 3,364 and 3,112 MB |

Before 1.16 slow parts often reached a process that did not have the page, so they had no HTML of their own.

## A shorter form for repeated markup, tried and left out

A sketch in Node for 1.10, with 1000 made-up rows of the same shape. "Short codes" replaces what each element repeats,
such as `",null,{"children":"`, by two characters, and the browser puts it back. "Template" sends the markup of a row
once, and then only the values. It is the smallest that this can get, and was only measured in size.

| What | Size | gzip | brotli | Extra work in the browser |
|---|---|---|---|---|
| Now | 363 kB | 21.7 kB | 10.9 kB | |
| Short codes | 166 kB | 17.1 kB | 9.8 kB | 2.6 ms |
| Template | 99 kB | 16.2 kB | 9.3 kB | not measured |
| Only the values, as Inertia does | 83 kB | 13.2 kB | 6.6 kB | |

Compression already removes most of the repetition. What is left to win is 1 to 5 kB on a page of 1000 rows, for a
second format that both sides must understand. **Serve pages compressed**; it does more.

## Cached components

Version 1.2 on the same computer, with the `memory` store: the middle of 101 runs, from asking
for the component to the finished answer. "Cached data" reads the rows from the cache and
renders them each time. Measure again with
`cargo test --release -p inertia-rsc --test measure_cache -- --ignored --nocapture`.

| What | Cached data | `#[use_cache]` component |
|---|---|---|
| The table, 10 rows | 0.03 ms | 0.04 ms |
| The table, 1000 rows | 2.0 ms | 3.4 ms |
| One line with a total of 1000 rows | 0.24 ms | 0.007 ms |

Rendering in Rust is fast, and elements are larger than the values in them, so **a cached
component is slower when it shows all that it has read**. It is much faster when it reads much
and shows little. A store on another computer adds its own time to both, more for larger entries.

## Making and writing server content

Version 1.14 against 1.13, a table with a client component in each row, on one processor core. Measure again with
`cargo test --release -p inertia-rsc --test measure_encoder -- --ignored --nocapture`.

| What | 1.13 | 1.14 |
|---|---|---|
| 10 rows, 3 kB | 22 µs | 14 µs |
| 1000 rows, 320 kB | 1.85 ms | 1.12 ms |
| Pieces of memory asked for, each row | 47 | 21 |

Tags, names of props and texts that are fixed in the markup are no longer copied, and a text is written straight into the
answer. The times above this were measured before that.

## When it pays off

These were not measured; they follow from how it works.

- When the code behind a page is large and the result small: formatting, Markdown, long
  conditions. That code stays in Rust and is never sent.
- When some data is slow. The page and each part appear as soon as they are ready.
- When a page needs much data to show little. Only what is shown leaves the server.

For a long table of plain values, an ordinary Inertia page is the better choice. Both can
be on one page.
