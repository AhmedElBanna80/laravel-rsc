import { useTransition } from 'react';

type Props = { title: string; done: boolean; finish: () => Promise<void>; remove: () => Promise<void> };

export default function TaskButtons({ title, done, finish, remove }: Props) {
  const [pending, start] = useTransition();
  return (
    <span className="buttons">
      <button disabled={pending} onClick={() => start(finish)} aria-label={`${done ? 'Open' : 'Finish'} ${title}`}>{done ? 'Open again' : 'Done'}</button>
      <button disabled={pending} onClick={() => start(remove)} aria-label={`Remove ${title}`}>Remove</button>
    </span>
  );
}
