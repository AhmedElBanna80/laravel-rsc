// `useServerInsertedHTML`: styles that a CSS-in-JS library has collected while Node renders the
// page, sent with the HTML that needs them. See server.tsx.

import { createContext, useContext, type ReactNode } from 'react';

export type Insert = () => ReactNode;
/** Only there while Node renders a page. */
export const ServerInserted = createContext<((insert: Insert) => void) | null>(null);
/** What an early `<Script>` has as its nonce. Rust puts the real one there: see middleware.rs. */
export const NoncePlace = createContext<string | undefined>(undefined);

/**
 * `insert` is called each time a piece of HTML is sent, and what it returns goes before that
 * piece: first in the `<head>`, and then with each slow part. It returns what is new since the
 * last time. In the browser this does nothing.
 */
export function useServerInsertedHTML(insert: Insert): void {
  useContext(ServerInserted)?.(insert);
}
