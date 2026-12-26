import { useState, useTransition } from 'react';

import type { Like } from '../actions';

/** Calls a Rust function from an event handler and uses what it returns. */
export default function LikeButton({ likes, like }: { likes: number; like: Like }) {
  const [returned, setReturned] = useState<number>();
  const [pending, startTransition] = useTransition();
  const click = () =>
    startTransition(async () => {
      const total = await like(1);
      startTransition(() => setReturned(total));
    });
  return (
    <button className="like" data-returned={returned} disabled={pending} onClick={click}>
      Likes: {likes}
    </button>
  );
}
