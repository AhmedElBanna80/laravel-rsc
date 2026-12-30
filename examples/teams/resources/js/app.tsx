import { createInertiaApp, router, type ResolvedComponent } from '@inertiajs/react';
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

// The team that is open is gone, or someone took the visitor out of it. The live content has asked for it again.
router.on('httpException', (event) => {
  if (event.detail.response.status !== 404) return;
  event.preventDefault();
  router.visit('/', { replace: true });
});
