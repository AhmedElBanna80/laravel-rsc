import { router } from '@inertiajs/react';
import { href } from 'inertia-rsc/navigation';
import { useState } from 'react';

import type { Sort } from '../server/app-routes';

/** Searches while you type. Without JavaScript it is an ordinary form. */
export default function SearchBox({ query, genre, sort }: { query: string; genre: string; sort: Sort }) {
  const [text, setText] = useState(query);
  const search = (q: string, sort: Sort) =>
    router.visit(href('/', { q, genre, sort: sort === 'title' ? undefined : sort }), {
      replace: true,
      preserveState: true,
      preserveScroll: true,
    });
  return (
    <form method="get" className="search" onSubmit={(event) => event.preventDefault()}>
      {genre && <input type="hidden" name="genre" value={genre} />}
      <input
        type="search"
        name="q"
        placeholder="Search in titles and reviews"
        aria-label="Search"
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          search(event.target.value, sort);
        }}
      />
      <select name="sort" aria-label="Sort by" value={sort} onChange={(event) => search(text, event.target.value as Sort)}>
        <option value="title">By title</option>
        <option value="rating">Best rated</option>
        <option value="reviews">Most reviewed</option>
      </select>
      <noscript><button type="submit">Search</button></noscript>
    </form>
  );
}
