import { Component, use, type ReactNode } from 'react';

import { decode, isDecoded, isServerContent, type ServerContent } from './decoder.js';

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
  return use(decode(content));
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
