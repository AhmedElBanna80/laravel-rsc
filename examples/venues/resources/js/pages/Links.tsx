import { Head } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';

export default function Links({ content }: { content: ServerContent }) {
  return (
    <>
      <Head title="Links" />
      <Rsc content={content} />
    </>
  );
}
