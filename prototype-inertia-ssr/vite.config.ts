// PROTOTYPE.
import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig } from 'vite';

export default defineConfig(({ command, isSsrBuild }) => ({
  plugins: [
    laravel({ input: ['resources/js/app.tsx'], ssr: 'resources/js/ssr.tsx', refresh: true }),
    inertia({ ssr: 'resources/js/ssr.tsx' }),
    react(),
  ],
  ssr: {
    // React's decoder reads globals when it loads, so rsc/clients.ts must run
    // first. A build hoists external imports above our own code, which breaks
    // that order, so the build bundles the decoder instead. The dev server
    // cannot inline this CommonJS package, and does not need to: it loads
    // imports in source order.
    noExternal: command === 'build' ? ['react-server-dom-webpack'] : [],
  },
  // Laravel Rust only uses SSR when `bootstrap/ssr/app.js` exists.
  build: isSsrBuild ? { rolldownOptions: { output: { entryFileNames: 'app.js' } } } : {},
}));
