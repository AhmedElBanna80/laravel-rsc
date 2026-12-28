import { useOptimistic, useState, useTransition } from 'react';

import { like } from '../../server/actions';

/** Calls a Rust function from an event handler and uses what it returns. */
export default function LikeButton({ likes }: { likes: number }) {
  const [returned, setReturned] = useState<number>();
  const [pending, startTransition] = useTransition();
  // The new number shows at once. If the call fails, the old one comes back.
  const [shown, show] = useOptimistic(likes);
  const click = () =>
    startTransition(async () => {
      show(likes + 1);
      const total = await like(1);
      startTransition(() => setReturned(total));
    });
  return (
    <button className="like" data-returned={returned} disabled={pending} onClick={click}>
      Likes: {shown}
    </button>
  );
}
