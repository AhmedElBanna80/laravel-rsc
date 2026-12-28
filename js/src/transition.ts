type ViewTransition = { types?: { add: (type: string) => void } };

/** Inertia's option for an animated change of page, with types that CSS can tell apart. */
export function transition(types: string[] | undefined): { viewTransition?: (transition: ViewTransition) => void } {
  if (types === undefined) return {};
  // Before the browser takes its picture of the old page, which it does after this.
  return { viewTransition: (transition) => types.forEach((type) => transition.types?.add(type)) };
}
