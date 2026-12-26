// How the arguments of a server action travel. Free of imports, as action.ts needs.

const isExact = (value: unknown) => Number.isSafeInteger(value) || (Number.isFinite(value) && !Number.isInteger(value));

/**
 * A copy of `value` that JSON does not change. What it would change without a word
 * is an error here. `form` gets each FormData, and gives what stands for it.
 */
export function encode(value: unknown, form: (form: FormData) => unknown): unknown {
  if (value === undefined || value === null) return null;
  if (typeof value === 'string' || typeof value === 'boolean' || isExact(value)) return value;
  if (typeof value === 'object') {
    if (value instanceof FormData) return form(value);
    if (value instanceof Date) return value.toISOString();
    if (Array.isArray(value)) return value.map((item) => encode(item, form));
    const prototype = Object.getPrototypeOf(value);
    if (prototype === Object.prototype || prototype === null) {
      const fields = Object.entries(value).filter(([, field]) => field !== undefined);
      return Object.fromEntries(fields.map(([name, field]) => [name, encode(field, form)]));
    }
  }
  const kind = typeof value === 'object' ? value.constructor?.name : typeof value === 'number' ? String(value) : typeof value;
  throw new Error(`A server action cannot receive this value: ${kind}. Pass plain objects, arrays, texts, numbers, dates or a FormData. A file must be in a FormData.`);
}

/** What the server looks for in the query of a call, next to the page's own. */
export const query = (id: string): string => `_rsc_action=${encodeURIComponent(id)}`;

/** The fields of a call that are not the visitor's start with `$`. */
export const ARGS = '$args';
