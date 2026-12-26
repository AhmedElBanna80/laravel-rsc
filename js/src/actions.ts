// Calling a Rust function from the browser.

import { router } from '@inertiajs/react';

import { slowPartsArrived } from './decoder.js';

/** Why a call to a server action failed. */
export class ActionError extends Error {
  override readonly name = 'ActionError';
  constructor(
    message: string,
    /** The HTTP status of the answer. */
    readonly status: number,
    /** Messages by field, when Laravel's validation refused the input. */
    readonly errors: Record<string, string[]> | undefined,
  ) {
    super(message);
  }
}

/** React calls this for each use of a server action. */
export async function callServer(id: string, args: unknown[]): Promise<unknown> {
  const token = /(?:^|; )XSRF-TOKEN=([^;]*)/.exec(document.cookie)?.[1];
  const response = await fetch('/_rsc/action', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Accept: 'application/json',
      ...(token && { 'X-XSRF-TOKEN': decodeURIComponent(token) }),
    },
    body: JSON.stringify({ id, args: args.map(encode) }),
  });
  const answer = await response.json().catch(() => ({}));
  if (!response.ok) {
    throw new ActionError(answer.message || `The server action failed (status ${response.status}).`, response.status, answer.errors);
  }
  if (typeof answer.redirect === 'string') {
    await finished((options) => router.visit(answer.redirect, options));
    return undefined;
  }
  await finished((options) => router.reload(options));
  return answer.result;
}

/**
 * The visit is done, and so are the slow parts of the page it brought. Until
 * then the action counts as pending, as in Next.js.
 */
function finished(visit: (options: { onSuccess: (page: Page) => void; onFinish: () => void }) => void): Promise<void> {
  return new Promise((resolve) => {
    let slowParts: Promise<unknown> = Promise.resolve();
    visit({
      onSuccess: (page) => void (slowParts = slowPartsArrived(page.props, page.version)),
      onFinish: () => void slowParts.then(() => resolve()),
    });
  });
}

type Page = { props: Record<string, unknown>; version: string | null };

function encode(value: unknown): unknown {
  if (!(value instanceof FormData)) return value;
  const fields = [...value];
  if (fields.some(([, field]) => typeof field !== 'string')) {
    throw new Error('A server action cannot receive files yet. Upload them with an Inertia form.');
  }
  return { $form: fields };
}
