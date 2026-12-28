// `<Head>` for `.rsx` files: the title and description of the page, by Inertia.

import { Head as InertiaHead } from '@inertiajs/react';
import { Children, createElement, Fragment, isValidElement, type ReactElement, type ReactNode } from 'react';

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

/**
 * Inertia writes each attribute as it is, also one that has no value. A later tag with the
 * same `name` wins, but a page can have several of one `property`, such as `og:image`.
 */
function plain(tag: Tag, at: number): ReactElement {
  const given = Object.entries(tag.props).filter(([, value]) => value !== null && value !== undefined && value !== false);
  const props = Object.fromEntries(given.map(([name, value]) => [name === 'httpEquiv' ? 'http-equiv' : name, value === true ? '' : value]));
  if (tag.type === 'meta' && props.name !== undefined) props['head-key'] ??= [props.name, props.media].filter(Boolean).join(' ');
  return createElement(tag.type as string, { ...props, key: at });
}
