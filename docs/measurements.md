# Measured against an ordinary Inertia page

The same table twice, with the same HTML: as a server component
([table.rsx](../examples/venues/resources/rsx/table.rsx)), and as an ordinary Inertia page
that gets the rows as a prop
([MeasureInertia.tsx](../examples/venues/resources/js/pages/MeasureInertia.tsx)). Each row
has one client component, a button. There are no slow parts.

Version 0.9 on an Apple M1 Pro, everything on one machine, optimized Rust and scripts,
Inertia's Node process running. Times are the middle of 21 runs and leave out the
network. Measure again with `examples/venues/run.sh measure`.

**10 rows**

| | Inertia | With server components |
|---|---|---|
| First visit: document (compressed) | 3.9 kB (1.1 kB) | 7.7 kB (1.3 kB) |
| First visit: until the document has arrived | 2.0 ms | 3.3 ms |
| First visit: until React has taken over | 13.9 ms | 14.7 ms |
| Navigation: answer (compressed) | 1.0 kB (0.4 kB) | 4.6 kB (0.7 kB) |
| Navigation: until the answer has arrived | 0.7 ms | 0.6 ms |
| Navigation: from click to the new rows | 3.4 ms | 3.6 ms |

**1000 rows**

| | Inertia | With server components |
|---|---|---|
| First visit: document (compressed) | 303.1 kB (26.8 kB) | 652.3 kB (36.0 kB) |
| First visit: until the document has arrived | 11.2 ms | 20.9 ms |
| First visit: until React has taken over | 71.7 ms | 101.3 ms |
| Navigation: answer (compressed) | 81.3 kB (11.0 kB) | 413.5 kB (20.9 kB) |
| Navigation: until the answer has arrived | 1.4 ms | 3.7 ms |
| Navigation: from click to the new rows | 11.5 ms | 18.6 ms |

**Scripts of an app with only this page, compressed**

| Inertia | With server components |
|---|---|
| 109.9 kB | 123.4 kB |

## What this says

- **For a page of rows, a server component sends more, not less.** It sends the finished
  elements of each row, where Inertia sends the bare values. Compression hides part of
  that: the compressed answer to a navigation is about 1.7 to 1.9 times as large here.
- **It also takes longer when there are many rows.** With 10 rows there is no difference
  that a visitor could notice.
- **The library adds about 14 kB of compressed scripts** to an app, once.

## When it pays off

These were not measured; they follow from how it works.

- When the code behind a page is large and the result small: formatting, Markdown, long
  conditions. That code stays in Rust and is never sent.
- When some data is slow. The page and each part appear as soon as they are ready.
- When a page needs much data to show little. Only what is shown leaves the server.

For a long table of plain values, an ordinary Inertia page is the better choice. Both can
be on one page.
