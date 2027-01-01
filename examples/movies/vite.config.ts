import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import inertiaRsc from 'inertia-rsc/vite';
import laravel from 'laravel-vite-plugin';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [
    laravel({ input: ['resources/js/app.tsx'], ssr: 'resources/js/ssr.tsx', refresh: true }),
    inertia({ ssr: 'resources/js/ssr.tsx' }),
    inertiaRsc({
      keepPages: 3, // As many as Next.js.
      scriptLimit: 140, // kB, compressed. The build fails when a page needs more.
      serve: 'cargo run -p movies -- serve',
    }),
    react(),
  ],
});
