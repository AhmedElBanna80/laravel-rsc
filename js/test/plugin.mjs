// What the Vite plugin does.
import { registerHooks } from 'node:module';

registerHooks({
  load: (url, context, next) =>
    url.endsWith('/dist/clients.js')
      ? { format: 'module', shortCircuit: true, source: "export const clients = {}, build = 'b', dev = false;" }
      : next(url, context),
});
