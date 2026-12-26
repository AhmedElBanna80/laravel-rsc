import { useState, useTransition } from 'react';

import { like } from '../../server/actions';

/** Calls a Rust function from an event handler and uses what it returns. */
export default function LikeButton({ likes }: { likes: number }) {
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
