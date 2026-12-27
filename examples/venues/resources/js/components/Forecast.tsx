import { use, useState } from 'react';

type Day = { name: string; degrees: number };

/** Gets a promise from Rust, and reads it with `use`. The `<Suspense>` around it waits. */
export default function Forecast({ days }: { days: Promise<Day[]> }) {
  const all = use(days);
  const [at, setAt] = useState(0);
  const day = all[at % all.length]!;
  return (
    <p className="forecast">
      <span>{`${day.name}: ${day.degrees} °C`}</span> <button onClick={() => setAt(at + 1)}>Next day</button>
    </p>
  );
}
