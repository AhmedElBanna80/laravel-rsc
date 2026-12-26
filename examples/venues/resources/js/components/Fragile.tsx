import { useState } from 'react';

/** A client component that fails in the browser, once. */
export default function Fragile() {
  const [broken, setBroken] = useState(false);
  if (broken) throw new Error('a hiccup in the browser');
  return <button className="fragile" onClick={() => setBroken(true)}>Break this</button>;
}
