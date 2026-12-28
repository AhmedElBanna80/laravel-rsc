// What a CSS-in-JS library does, in short: each style is written once, when it is first used.
import { createContext, useContext, useInsertionEffect } from 'react';

export type Sheet = { fresh: string[]; known: Set<string> };
export const SheetContext = createContext<Sheet | null>(null);

export function useCss(name: string, css: string): string {
  const sheet = useContext(SheetContext);
  if (typeof document === 'undefined' && sheet && !sheet.known.has(name)) {
    sheet.known.add(name);
    sheet.fresh.push(`.${name}{${css}}`);
  }
  useInsertionEffect(() => {
    if (document.querySelector(`style[data-css~="${name}"]`)) return;
    const style = document.createElement('style');
    style.dataset.css = name;
    style.textContent = `.${name}{${css}}`;
    document.head.append(style);
  }, [name, css]);
  return name;
}
