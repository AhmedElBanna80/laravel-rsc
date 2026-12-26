import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig } from 'vite';

export default defineConfig(({ isSsrBuild }) => ({
  plugins: [
    laravel({ input: ['resources/js/app.tsx'], ssr: 'resources/js/ssr.tsx', refresh: true }),
    inertia({ ssr: 'resources/js/ssr.tsx' }),
    react(),
  ],
  // Laravel Rust only uses server rendering when `bootstrap/ssr/app.js` exists.
  build: isSsrBuild ? { rolldownOptions: { output: { entryFileNames: 'app.js' } } } : {},
}));
