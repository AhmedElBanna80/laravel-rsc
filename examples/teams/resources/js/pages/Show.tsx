import { Rsc, type ServerContent } from 'inertia-rsc';

/** Every page of this app: its content and its title come from `resources/rsx/pages.rsx`. */
export default function Show({ content }: { content: ServerContent }) {
  return <Rsc content={content} />;
}
