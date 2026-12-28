// The app's client components. The Vite plugin replaces this file: see vite.ts.

import type { ComponentType } from 'react';

/** A component, read when it is used: files that import each other may not be ready before. */
export type Client = (() => ComponentType<any>) | { load: () => Promise<unknown> };

export const clients: Record<string, Client> = {};
/** Which set of client components these scripts have. Rust sends the same id. */
export const build: string | undefined = undefined;
/** Do these scripts have React's development build? */
export const dev: boolean = false;
/** How many pages that the visitor has left keep their state. */
export const keepPages: number = 0;
/** Do visits and actions wait while the connection is gone? */
export const offline: boolean = false;
