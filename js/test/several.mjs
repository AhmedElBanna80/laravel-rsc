// Inertia's server in two processes, for server.test.mjs.
import cluster from 'node:cluster';
import os from 'node:os';
import { syncBuiltinESMExports } from 'node:module';

import createServer from '@inertiajs/react/server';
import { createElement } from 'react';

import './plugin.mjs';

// After the first ones: a build that cannot start.
if (process.argv[3] === 'broken' && cluster.worker?.id > 2) throw new Error('a broken build');

os.availableParallelism = () => 2;
syncBuiltinESMExports();
const { renderPages } = await import('../dist/server.js');
const { Rsc } = await import('../dist/index.js');
const Page = ({ content }) => {
  // As a mistake in an app does, outside of what React can catch.
  if (content.flight.includes('crash')) setImmediate(() => { throw new Error('a crash'); });
  return createElement('main', null, createElement(Rsc, { content }));
};
renderPages({ resolve: () => Page }); // As Vite does when it loads the file again.
createServer(renderPages({ resolve: () => Page }), { port: Number(process.argv[2]), host: '127.0.0.1', cluster: true });
