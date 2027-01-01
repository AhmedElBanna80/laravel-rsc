// While you develop: what Rust does not check because of a TypeScript error is on the page, until it is repaired.
// Vite sends it. A build has nothing of this: only the module that Vite's dev server makes imports it.

export const NOTICES = 'inertia-rsc:notices';
const ID = 'inertia-rsc-notices';

/** `import.meta.hot`, as far as it is used here. */
export type Hot = {
  on(event: typeof NOTICES, heard: (errors: string[]) => void): void;
  send(event: typeof NOTICES): void;
};

export function showNotices(hot: Hot): void {
  hot.on(NOTICES, show);
  hot.send(NOTICES); // For those from before this page was opened.
}

function show(errors: string[]): void {
  const text = errors.join('\n\n');
  const old = document.getElementById(ID);
  if ((old?.dataset.text ?? '') === text) return;
  old?.remove();
  if (text === '') return;
  const title = 'Rust does not check what these client components are given, until this is fixed:';
  console.warn(`inertia-rsc: ${title}\n${text}`);

  const host = document.createElement('div');
  host.id = ID;
  host.dataset.text = text;
  // The styles of the app stay outside, and no Content-Security-Policy stops those that a script sets.
  const inside = host.attachShadow({ mode: 'open' });
  const box = make('section', 'position:fixed;inset:auto 1rem 1rem;z-index:99998;max-height:40vh;overflow:auto;padding:.75rem 1rem;border-left:4px solid #b45309;background:#fff7ed;color:#431407;font:14px/1.5 system-ui,sans-serif;box-shadow:0 2px 12px #0006');
  box.tabIndex = 0; // The keyboard can scroll it.
  box.setAttribute('role', 'status');
  const hide = make('button', 'float:right;margin-left:1rem;padding:.1rem .6rem;border:1px solid;border-radius:4px;background:none;color:inherit;font:inherit;cursor:pointer', 'Hide');
  hide.addEventListener('click', () => box.remove()); // Until they change.
  box.append(hide, make('strong', '', title), make('pre', 'margin:.5rem 0 0;white-space:pre-wrap;overflow-wrap:anywhere;font:13px/1.5 ui-monospace,monospace', text));
  inside.append(box);
  document.body.append(host);
}

function make(tag: string, style: string, text = ''): HTMLElement {
  const element = document.createElement(tag);
  element.style.cssText = style;
  element.textContent = text;
  return element;
}
