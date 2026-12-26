import { usePage } from '@inertiajs/react';
import { Component, startTransition, use, useEffect, useState, type ReactNode } from 'react';

import { decode, isDecoded, isServerContent, needsRequest, requestTree, type ServerContent } from './decoder.js';

export type RscProps = {
  content: ServerContent;
  /** Shown in place of the content when it cannot be shown. Default: nothing. */
  errorFallback?: ReactNode;
};

/** Shows server content that a Rust handler rendered. */
export function Rsc({ content, errorFallback = null }: RscProps): ReactNode {
  return (
    <Contain content={content} fallback={errorFallback}>
      <Content content={content} />
    </Contain>
  );
}

function Content({ content }: { content: ServerContent }): ReactNode {
  if (!isServerContent(content)) {
    throw new Error('<Rsc> needs a prop made by `rsc.render(...)` in Rust.');
  }
  // Node renders in one pass and cannot wait for a decode that starts now.
  if (typeof document === 'undefined' && !isDecoded(content)) {
    throw new Error(
      'This server content was not decoded before Node rendered the page. Call `await preloadServerContent(page.props)` in ssr.tsx, and pass the content as a top-level page prop.',
    );
  }
  return <Shown content={content} />;
}

function Shown({ content }: { content: ServerContent }): ReactNode {
  const { props, version } = usePage();
  const [shown, setShown] = useState(() => ({ content, tree: decode(content) }));
  // The same page again: a reload, or a refresh after a change. As in Next.js,
  // what is on screen stays until the new version is there.
  const refreshing = content !== shown.content && content.url === shown.content.url && needsRequest(content);

  useEffect(() => {
    if (!needsRequest(content)) {
      setShown((now) => (now.content === content ? now : { content, tree: decode(content) }));
      return;
    }
    let current = true;
    // The same content can be in two props. Rust labels it with the first name.
    const name = Object.keys(props).find((key) => (props[key] as ServerContent | null)?.id === content.id);
    if (name === undefined) {
      reportError(new Error('The slow parts of this server content cannot be asked for: it is not a top-level prop of the page.'));
      return;
    }
    const { tree, ended, cancel } = requestTree(content.url, name, version);
    // In a transition, so that React does not go back to a fallback for a part
    // that is on screen.
    const show = () => current && startTransition(() => setShown({ content, tree }));
    // A refresh waits for all of it, so that a failure changes nothing.
    if (refreshing) ended.then(show, reportError);
    else tree.then(show, show);
    return () => {
      current = false;
      cancel();
    };
  }, [content]);

  return use(content === shown.content || refreshing ? shown.tree : decode(content));
}

type ContainProps = { content: ServerContent; fallback: ReactNode; children: ReactNode };
type ContainState = { content: ServerContent; failed: boolean };

/** Keeps the rest of the page when the content fails. New content gets a new try. */
class Contain extends Component<ContainProps, ContainState> {
  override state: ContainState = { content: this.props.content, failed: false };

  static getDerivedStateFromError(): Partial<ContainState> {
    return { failed: true };
  }

  static getDerivedStateFromProps(props: ContainProps, state: ContainState): ContainState | null {
    return props.content === state.content ? null : { content: props.content, failed: false };
  }

  override render(): ReactNode {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}
