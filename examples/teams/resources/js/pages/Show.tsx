import { usePage } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';

/** Every page of this app: its content and its title come from `resources/rsx/pages.rsx`. */
export default function Show({ content }: { content: ServerContent }) {
  const { message } = usePage().flash;
  return (
    <>
      {typeof message === 'string' && <p role="status" className="message">{message}</p>}
      <Rsc content={content} />
    </>
  );
}
