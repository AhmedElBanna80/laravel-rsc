import { Head } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';

/** Every page of this app: its content comes from `resources/rsx/pages.rsx`. */
export default function Show({ title, content }: { title: string; content: ServerContent }) {
  return (
    <>
      <Head title={title} />
      <Rsc content={content} />
    </>
  );
}
