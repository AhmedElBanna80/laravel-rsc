// Which page is open inside another one, for the parts of this package that send requests.

export type PageData = { component: string; props: Record<string, unknown>; url: string };
/** The prop `$slot` of a page that has something open. */
export type Opened = { name: string; behind: string };

/** `modal` for the prop `content@modal`. */
export const slotOf = (prop: string): string | undefined => (prop.includes('@') ? prop.slice(prop.lastIndexOf('@') + 1) : undefined);
/** `content` for the prop `content@modal`: its name in the answer that it came from. */
export const nameOf = (prop: string): string => (prop.includes('@') ? prop.slice(0, prop.lastIndexOf('@')) : prop);

const mounted = new Map<string, number>();
export const open = {
  current: undefined as (Opened & { url: string }) | undefined,
  has: (name: string): boolean => mounted.has(name),
  mount(name: string): () => void {
    mounted.set(name, (mounted.get(name) ?? 0) + 1);
    return () => {
      const left = mounted.get(name)! - 1;
      if (left > 0) return void mounted.set(name, left);
      mounted.delete(name);
      if (mounted.size === 0) open.current = undefined;
    };
  },
  show({ props, url }: PageData): void {
    const opened = props.$slot as Opened | undefined;
    open.current = opened && { ...opened, url: url.replace(/#.*/, '') };
  },
};
