import { Link } from '@inertiajs/react';
import { use, useState } from 'react';

type Movie = { id: number; title: string; year: number };

/** One movie at a time. Rust gives a promise, so the page does not wait for it. */
export default function Similar({ movies }: { movies: Promise<Movie[]> }) {
  const all = use(movies);
  const [at, setAt] = useState(0);
  const movie = all[at % all.length];
  if (!movie) return <p className="empty">There is no other movie of this genre.</p>;
  return (
    <p className="similar">
      <Link href={`/movies/${movie.id}`}>{`${movie.title} (${movie.year})`}</Link>
      {all.length > 1 && <button onClick={() => setAt(at + 1)}>Next</button>}
    </p>
  );
}
