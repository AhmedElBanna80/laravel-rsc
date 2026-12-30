import { createInertiaApp, type ResolvedComponent } from '@inertiajs/react';
import { echo } from '@inertiajs/react/echo';
import { configureEcho } from '@laravel/echo-react';
import { mountWithServerContent } from 'inertia-rsc';

import '../css/app.css';

configureEcho({ broadcaster: 'reverb', namespace: false });

createInertiaApp({
  live: echo(), // The content of a team is a live prop: see src/live.rs.
  resolve: (name) => import.meta.glob<ResolvedComponent>('./pages/**/*.tsx')[`./pages/${name}.tsx`]!(),
  setup: mountWithServerContent,
});
