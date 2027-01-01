import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import inertiaRsc from 'inertia-rsc/vite';
import laravel from 'laravel-vite-plugin';
import { defineConfig } from 'vite';

export default defineConfig(({ isSsrBuild }) => ({
  plugins: [
    laravel({ input: ['resources/js/app.tsx'], ssr: 'resources/js/ssr.tsx', refresh: true }),
    inertia({ ssr: 'resources/js/ssr.tsx' }),
    inertiaRsc({ offline: true, webVitalsAttribution: true, scriptLimit: 150 }),
    react(),
  ],
  // The file for Node holds its packages, so that a server needs no node_modules. Laravel's starter app has the same line.
  ssr: isSsrBuild ? { noExternal: true } : undefined,
}));
