import { createInertiaApp, type ResolvedComponent } from '@inertiajs/react';
import { lazyClient, mountWithServerContent, registerClientComponents } from 'inertia-rsc';

import '../css/app.css';
import LikeButton from './components/LikeButton';
import NoteForm from './components/NoteForm';
import SearchBox from './components/SearchBox';
import SubmitButton from './components/SubmitButton';

registerClientComponents({
  SearchBox,
  LikeButton,
  NoteForm,
  SubmitButton,
  // Its code is fetched only when a page first shows a venue card.
  FavoriteButton: lazyClient(() => import('./components/FavoriteButton')),
});

createInertiaApp({
  resolve: (name) => import.meta.glob<ResolvedComponent>('./pages/**/*.tsx')[`./pages/${name}.tsx`]!(),
  setup({ el, App, props }) {
    void mountWithServerContent(el!, <App {...props} />, props);
  },
});
