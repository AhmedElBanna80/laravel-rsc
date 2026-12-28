// The Vite plugin replaces this file when it has the option `imageLoader`: see vite.ts.

/** Makes the address of a picture, for a service that resizes them. */
export type ImageLoader = (picture: { src: string; width: number; quality?: number }) => string;

export const loader: ImageLoader | undefined = undefined;
