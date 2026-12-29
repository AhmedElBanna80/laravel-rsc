// Inertia's server in two processes, for server.test.mjs.
import os from 'node:os';
import { syncBuiltinESMExports } from 'node:module';

import createServer from '@inertiajs/react/server';
import { createElement } from 'react';

import './plugin.mjs';

os.availableParallelism = () => 2;
syncBuiltinESMExports();
const { renderPages } = await import('../dist/server.js');
const { Rsc } = await import('../dist/index.js');
const Page = ({ content }) => createElement('main', null, createElement(Rsc, { content }));
createServer(renderPages({ resolve: () => Page }), { port: Number(process.argv[2]), host: '127.0.0.1', cluster: true });
