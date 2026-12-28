import { Rsc, type ServerContent } from 'inertia-rsc';

import Offline from '../Offline';

export default function Show({ content }: { content: ServerContent }) {
  return (
    <>
      <Offline />
      <Rsc content={content} />
    </>
  );
}
