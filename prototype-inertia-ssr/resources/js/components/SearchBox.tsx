import { router } from '@inertiajs/react';
import { useState } from 'react';

/**
 * PROTOTYPE. Searches as you type through Inertia's router, so the request is
 * an ordinary Inertia visit that Rust answers. `preserveState` keeps this
 * component (and its focus) mounted while the server-rendered list changes.
 */
export default function SearchBox({ query }: { query: string }) {
  const [value, setValue] = useState(query);
  return (
    <form method="get" onSubmit={(event) => event.preventDefault()}>
      <input
        className="search"
        type="search"
        name="q"
        placeholder="Search by name or city"
        aria-label="Search venues"
        value={value}
        onChange={(event) => {
          const next = event.target.value;
          setValue(next);
          // The page it is on: / and /slow both use this component.
          router.get(window.location.pathname, next ? { q: next } : {}, {
            replace: true,
            preserveState: true,
            preserveScroll: true,
          });
        }}
      />
    </form>
  );
}
