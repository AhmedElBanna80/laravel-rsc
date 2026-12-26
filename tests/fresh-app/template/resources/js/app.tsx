import { createInertiaApp, type ResolvedComponent } from '@inertiajs/react';
import { mountWithServerContent } from 'inertia-rsc';

createInertiaApp({
  resolve: (name) => import.meta.glob<ResolvedComponent>('./pages/**/*.tsx')[`./pages/${name}.tsx`]!(),
  setup: mountWithServerContent,
});
