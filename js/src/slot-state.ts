// Which page is open inside another one, for the parts of this package that send requests.

import { isServerContent, needsRequest } from './decoder.js';

export type PageData = {
  component: string;
  props: Record<string, unknown>;
  url: string;
  version?: string | null;
  encryptHistory?: boolean;
  sharedProps?: string[];
  /** Inertia's, by the name of the prop: which broadcasts say that it has changed. */
  liveProps?: Record<string, unknown>;
};
/** The prop `$slot` of a page that has something open. */
export type Opened = { name: string; behind: string };

/** `modal` for the prop `content@modal`. */
export const slotOf = (prop: string): string | undefined => (prop.includes('@') ? prop.slice(prop.lastIndexOf('@') + 1) : undefined);
/** `content` for the prop `content@modal`: its name in the answer that it came from. */
export const nameOf = (prop: string): string => (prop.includes('@') ? prop.slice(0, prop.lastIndexOf('@')) : prop);

/** Props or live props without what is open. */
export const withoutSlots = (all: Record<string, unknown> = {}) => Object.fromEntries(Object.entries(all).filter(([key]) => slotOf(key) === undefined));
/** Only what is open. */
export const onlySlots = (all: Record<string, unknown> = {}) => Object.fromEntries(Object.entries(all).filter(([key]) => slotOf(key) !== undefined));
/**
 * What follows changes and has to be asked for when the page comes from the browser's history. Not an optional prop that
 * nobody has asked for, and not content with slow parts: that asks for all of itself again. What is open is asked for twice
 * then: when it is gone, only `both` in http.ts closes it.
 */
export const livePropsOf = ({ props, liveProps = {} }: PageData): string[] =>
  Object.keys(liveProps).filter((path) => {
    // Laravel writes nested ones as `stats.count`.
    const value = props[path] ?? path.split('.').reduce<unknown>((value, key) => (value as Record<string, unknown> | null | undefined)?.[key], props);
    return value !== undefined && !(slotOf(path) === undefined && isServerContent(value) && needsRequest(value));
  });
/** The live entry of what is open, for the page that it is open in. */
export const liveIn = (name: string, prop: string, { liveProps }: PageData): Record<string, unknown> =>
  liveProps?.[prop] ? { [`${prop}@${name}`]: liveProps[prop] } : {};

const mounted = new Map<string, number>();
export const open = {
  current: undefined as (Opened & { url: string }) | undefined,
  /** What is on screen. */
  page: undefined as PageData | undefined,
  has: (name: string): boolean => mounted.has(name),
  mount(name: string): () => void {
    mounted.set(name, (mounted.get(name) ?? 0) + 1);
    return () => {
      const left = mounted.get(name)! - 1;
      if (left > 0) return void mounted.set(name, left);
      mounted.delete(name);
      if (mounted.size === 0) open.current = open.page = undefined;
    };
  },
  show(page: PageData): void {
    const { props, url } = page;
    open.page = page;
    const opened = props.$slot as Opened | undefined;
    open.current = opened && { ...opened, url: url.replace(/#.*/, '') };
  },
};
