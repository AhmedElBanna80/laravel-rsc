// Inertia's Node process. It turns a page into HTML for a first visit; the
// server components inside were already rendered by Rust.
import { createInertiaApp, type ResolvedComponent } from '@inertiajs/react';
import createServer from '@inertiajs/react/server';
import { preloadServerContent } from 'inertia-rsc';
import { renderToString } from 'react-dom/server';

createServer(async (page) => {
  await preloadServerContent(page.props);
  return createInertiaApp({
    page,
    render: renderToString,
    resolve: (name) => import.meta.glob<ResolvedComponent>('./pages/**/*.tsx', { eager: true })[`./pages/${name}.tsx`]!,
    setup: ({ App, props }) => <App {...props} />,
  });
});
