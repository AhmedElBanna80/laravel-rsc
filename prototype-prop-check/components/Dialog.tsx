// PROTOTYPE. Children, plus an optional callback that only another client component can pass.
import type { ReactNode } from 'react';

export default function Dialog({ title, onClose, children }: { title: string; onClose?: () => void; children: ReactNode }) {
  return (
    <section>
      <h2>{title}</h2>
      {onClose ? <button onClick={onClose}>Close</button> : null}
      {children}
    </section>
  );
}
