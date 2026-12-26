import { createInertiaApp, type ResolvedComponent } from '@inertiajs/react';
import { mountWithServerContent } from 'inertia-rsc';

import '../css/app.css';

createInertiaApp({
  resolve: (name) => import.meta.glob<ResolvedComponent>('./pages/**/*.tsx')[`./pages/${name}.tsx`]!(),
  setup({ el, App, props }) {
    void mountWithServerContent(el!, <App {...props} />, props);
  },
});
