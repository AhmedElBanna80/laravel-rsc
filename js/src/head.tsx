// `<Head>` for `.rsx` files: the title and description of the page, by Inertia.

import { Head as InertiaHead } from '@inertiajs/react';
import { Children, cloneElement, Fragment, isValidElement, type ReactElement, type ReactNode } from 'react';

type Tag = ReactElement<Record<string, unknown> & { children?: ReactNode }>;

/** The tags in it, also those in lists. */
const tags = (nodes: ReactNode): Tag[] =>
  Children.toArray(nodes).flatMap((node) => {
    if (!isValidElement(node)) return [];
    const tag = node as Tag;
    return tag.type === Fragment ? tags(tag.props.children) : [tag];
  });

const text = (node: ReactNode): string =>
  Children.toArray(node)
    .map((part) => (typeof part === 'string' || typeof part === 'number' ? String(part) : ''))
    .join('');

export default function Head({ children }: { children: ReactNode }) {
  let title: string | undefined;
  const others: ReactNode[] = [];
  for (const tag of tags(children)) {
    if (tag.type === 'title') title = text(tag.props.children);
    else if (tag.type === 'meta' || tag.type === 'link') others.push(plain(tag, others.length));
  }
  // Inertia escapes a title only when it is given like this.
  return (
    <InertiaHead {...(title !== undefined && { title })}>{others}</InertiaHead>
  );
}

/** Inertia writes attributes by the name they have here. A later tag for the same thing wins. */
function plain(tag: Tag, at: number): ReactElement {
  const { httpEquiv, name, property } = tag.props;
  const same = tag.type === 'meta' ? (name ?? property) : undefined;
  return cloneElement(tag, {
    key: at,
    ...(httpEquiv !== undefined && { httpEquiv: undefined, 'http-equiv': httpEquiv }),
    ...(same !== undefined && tag.props['head-key'] === undefined && { 'head-key': String(same) }),
  });
}
