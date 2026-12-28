import { useState, type ReactNode } from 'react';

export default function Counter({ start, children }: { start: number; children: ReactNode }) {
  const [count, setCount] = useState(start);
  return (
    <button className="counter" onClick={() => setCount(count + 1)}>
      {children} {count}
    </button>
  );
}
