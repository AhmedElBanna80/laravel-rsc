import { useState } from 'react';

/** Keeps what is typed for as long as its page stays. */
export default function Note() {
  const [text, setText] = useState('');
  return <input aria-label="Note" value={text} onChange={(event) => setText(event.target.value)} />;
}
