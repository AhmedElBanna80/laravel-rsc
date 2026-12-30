import { usePage } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';
import { useEffect, useState } from 'react';

const LONG_ENOUGH_TO_READ = 10_000;
const NOTHING = {};

/** Every page of this app: its content and its title come from `resources/rsx/pages.rsx`. */
export default function Show({ content }: { content: ServerContent }) {
  return (
    <>
      <Message />
      <Rsc content={content} />
    </>
  );
}

/** What an action has said. Inertia has it only until the page changes, also when that is because of someone else. */
function Message() {
  const { flash } = usePage();
  const [{ seen, said }, set] = useState({ seen: flash, said: flash });
  if (flash !== seen) set({ seen: flash, said: typeof flash.message === 'string' ? flash : said });
  useEffect(() => {
    const timer = setTimeout(() => set((now) => ({ ...now, said: NOTHING })), LONG_ENOUGH_TO_READ);
    return () => clearTimeout(timer);
  }, [said]);
  return typeof said.message === 'string' && <p role="status" className="message">{said.message}</p>;
}
