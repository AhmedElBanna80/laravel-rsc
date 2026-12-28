import type { ResolvedComponent } from '@inertiajs/react';
import createServer from '@inertiajs/react/server';
import { renderPages } from 'inertia-rsc/server';

const pages = import.meta.glob<ResolvedComponent>('./pages/**/*.tsx', { eager: true });

createServer(renderPages({ resolve: (name) => pages[`./pages/${name}.tsx`]! }), { host: '127.0.0.1' });
