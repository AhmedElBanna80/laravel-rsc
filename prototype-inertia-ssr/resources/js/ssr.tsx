// PROTOTYPE. Entry of Inertia's Node SSR process. Node only turns a page into
// HTML for the first visit; the server components inside were rendered by Rust.
import { createInertiaApp } from '@inertiajs/react';
import createServer from '@inertiajs/react/server';
import { renderToString } from 'react-dom/server';

import FavoriteButton from './components/FavoriteButton';
import Loading from './components/Loading';
import SearchBox from './components/SearchBox';
import { preload } from './rsc';
import { registerClientComponents } from './rsc/clients';

// Registered directly (not lazily), so their HTML is part of the first response.
registerClientComponents({ SearchBox, FavoriteButton, Loading });

createServer(async (page) => {
  // `renderToString` cannot wait, so decode Rust's output before it starts.
  await preload(page.props);
  return createInertiaApp({
    page,
    render: renderToString,
    resolve: (name) => {
      const pages = import.meta.glob('./pages/**/*.tsx', { eager: true });
      return pages[`./pages/${name}.tsx`];
    },
    setup: ({ App, props }) => <App {...props} />,
  });
});
