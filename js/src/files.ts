// Pages as files, on a host without the app: `export_pages`, or `output: 'export'` in Next.js. Such a host gives the same
// file whatever the headers say, so a visit asks for another one: `/films/1.json` for the page `/films/1`.

type Config = { method: string; url: string; headers?: Record<string, unknown> };
type Answer = { status: number; data: string; headers: Record<string, string> };
type Page = { url: string; version?: string | null };

let inUse = false;
/** Where the host has the site: empty, or like `/project`. */
let under = '';

/** Any server content says so. */
export function seenFile(content: { as_file?: boolean; files_under?: string }): void {
  if (content.as_file !== true) return;
  inUse = true;
  // As the browser writes addresses: `/caf%C3%A9`.
  under = content.files_under ? new URL(content.files_under, location.href).pathname : '';
}

/** The address of the file for a visit, when there is one. */
export function fileFor({ method, url, headers = {} }: Config, here = location.href): string | undefined {
  if (!inUse || method.toLowerCase() !== 'get' || !('X-Inertia' in headers)) return undefined;
  const { origin, pathname } = new URL(url, here);
  if (origin !== new URL(here).origin) return undefined;
  // Some hosts send `/films/1` on to `/films/1/`.
  const path = pathname.replace(/\/$|\.html$/, '');
  return `${origin}${path === under ? `${under}/index` : path}.json`;
}

/** Sends a visit. A file is a whole page, so what should open in a `<Slot>` opens as a page. `whole` gives its address with the fields of a form. Where there is no file for it, the browser loads the address, and the host says what is there. */
export async function throughFiles<C extends Config>(config: C, whole: (config: C) => string, send: (config: C) => Promise<Answer>): Promise<Answer> {
  const file = fileFor(config);
  if (file === undefined) return send(config);
  const { headers = {} } = config;
  const url = whole(config);
  let answer: Answer | undefined;
  try {
    if (!('X-Rsc-Slot' in headers)) answer = await send({ ...config, url: file });
  } catch (error) {
    // Without a connection, or when the visitor went elsewhere, it is as with the app.
    if ((error as { response?: unknown }).response === undefined) throw error;
  }
  const page = answer && pageIn(answer.data);
  // The site has been written again, and the scripts of this page do not know the new ones.
  const isNew = page && (page.version ?? '') !== (headers['X-Inertia-Version'] ?? '');
  if (answer && page && !isNew) {
    const { search } = new URL(url, location.href);
    return { ...answer, data: JSON.stringify({ ...page, url: page.url + search }), headers: { ...answer.headers, 'x-inertia': 'true' } };
  }
  // The click that follows gets this answer, and Inertia then loads the address.
  if (headers.Purpose === 'prefetch') return { status: 409, data: '', headers: { 'x-inertia-location': url } };
  location.assign(url);
  return new Promise(() => {}); // The document replaces this page.
}

/** A host may answer with a page of its own instead of "not found". */
function pageIn(data: string): Page | undefined {
  try {
    const page = JSON.parse(data) as Page;
    return typeof page.url === 'string' && 'component' in page ? page : undefined;
  } catch {
    return undefined;
  }
}
