// PROTOTYPE. Browser entry.
import { createInertiaApp } from '@inertiajs/react';
import { createRoot, hydrateRoot } from 'react-dom/client';

import '../css/app.css';
import Loading from './components/Loading';
import SearchBox from './components/SearchBox';
import { preload } from './rsc';
import { lazyClient, registerClientComponents } from './rsc/clients';

registerClientComponents({
  SearchBox,
  Loading,
  // Its code is fetched only when a page first shows a venue card.
  FavoriteButton: lazyClient(() => import('./components/FavoriteButton')),
});

createInertiaApp({
  resolve: (name) => {
    const pages = import.meta.glob('./pages/**/*.tsx');
    return pages[`./pages/${name}.tsx`]();
  },
  setup({ el, App, props }) {
    // Decode the first page's server content before React touches the page.
    void preload(props.initialPage.props).then(() => {
      const app = <App {...props} />;
      // Adopt the HTML Node rendered. If the SSR process was down, the element
      // is empty and the page is rendered in the browser instead.
      if (el!.hasChildNodes()) hydrateRoot(el!, app);
      else createRoot(el!).render(app);
    });
  },
});
