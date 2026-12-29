# Measured against an ordinary Inertia page

The same table twice, with the same HTML: as a server component
([table.rsx](../examples/venues/resources/rsx/table.rsx)), and as an ordinary Inertia page
that gets the rows as a prop
([MeasureInertia.tsx](../examples/venues/resources/js/pages/MeasureInertia.tsx)). Each row
has one client component, a button. There are no slow parts.

Version 0.9 on an Apple M1 Pro, everything on one machine, optimized Rust and scripts,
Inertia's Node process running. Times are the middle of 21 runs and leave out the
network. Sizes are compressed with gzip. Measure again with `examples/venues/run.sh measure`.

**10 rows**

| | Inertia | With server components |
|---|---|---|
| First visit: document (compressed) | 3.9 kB (1.1 kB) | 7.7 kB (1.3 kB) |
| First visit: until the document has arrived | 1.2 ms | 1.2 ms |
| First visit: until React has taken over | 11.7 ms | 12.6 ms |
| Navigation: answer (compressed) | 1.0 kB (0.4 kB) | 4.6 kB (0.7 kB) |
| Navigation: until the answer has arrived | 0.3 ms | 0.4 ms |
| Navigation: from click to the new rows | 3.0 ms | 3.9 ms |

**1000 rows**

| | Inertia | With server components |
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

## What this says

- **For a page of rows, a server component sends more, not less.** It sends the finished
  elements of each row, where Inertia sends the bare values. Compression hides part of
  that: the compressed answer to a navigation is about 1.7 to 1.9 times as large here.
- **It also takes longer when there are many rows.** With 10 rows there is no difference
  that a visitor could notice.
- **The library adds about 13 kB of compressed scripts** to an app, once.

## A shorter form for repeated markup, tried and left out

A sketch in Node for 1.10, with 1000 made-up rows of the same shape. "Short codes" replaces what each element repeats,
such as `",null,{"children":"`, by two characters, and the browser puts it back. "Template" sends the markup of a row
once, and then only the values. It is the smallest that this can get, and was only measured in size.

| | Size | gzip | brotli | Extra work in the browser |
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

| | Cached data | `#[use_cache]` component |
|---|---|---|
| The table, 10 rows | 0.03 ms | 0.04 ms |
| The table, 1000 rows | 2.0 ms | 3.4 ms |
| One line with a total of 1000 rows | 0.24 ms | 0.007 ms |

Rendering in Rust is fast, and elements are larger than the values in them, so **a cached
component is slower when it shows all that it has read**. It is much faster when it reads much
and shows little. A store on another computer adds its own time to both, more for larger entries.

## When it pays off

These were not measured; they follow from how it works.

- When the code behind a page is large and the result small: formatting, Markdown, long
  conditions. That code stays in Rust and is never sent.
- When some data is slow. The page and each part appear as soon as they are ready.
- When a page needs much data to show little. Only what is shown leaves the server.

For a long table of plain values, an ordinary Inertia page is the better choice. Both can
be on one page.
