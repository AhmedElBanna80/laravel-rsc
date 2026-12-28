import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import inertiaRsc from 'inertia-rsc/vite';
import laravel from 'laravel-vite-plugin';
import { defineConfig } from 'vite';

export default defineConfig(({ isSsrBuild }) => ({
  plugins: [
    laravel({ input: ['resources/js/app.tsx'], ssr: 'resources/js/ssr.tsx', refresh: true }),
    inertia({ ssr: 'resources/js/ssr.tsx' }),
    inertiaRsc({ offline: true, webVitalsAttribution: true }),
    react(),
  ],
  build: isSsrBuild ? { rolldownOptions: { output: { entryFileNames: 'app.js' } } } : {},
}));
