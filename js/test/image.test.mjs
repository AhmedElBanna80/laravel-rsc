// The addresses of pictures, with a service of the app's own.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import test from 'node:test';

let source = 'export const loader = undefined;';
registerHooks({ load: (url, context, next) => (url.includes('/dist/image-loader.js') ? { format: 'module', shortCircuit: true, source } : next(url, context)) });
const { getImageProps } = await import('../dist/image.js');
const picture = { src: '/a.jpg', alt: '', width: 300, height: 200 };
const loader = ({ src, width, quality }) => `https://img.test/${width}/${quality ?? 'auto'}${src}`;

test('ours by default', () => {
  assert.equal(getImageProps(picture).props.src, '/_image?url=%2Fa.jpg&w=640&q=75');
});

test("a component's own", () => {
  const { props } = getImageProps({ ...picture, loader });
  assert.equal(props.srcSet, 'https://img.test/384/auto/a.jpg 1x, https://img.test/640/auto/a.jpg 2x');
  assert.ok(!('loader' in props) && !('quality' in props));
  assert.equal(getImageProps({ ...picture, quality: 40, src: '/a.svg', loader }).props.src, 'https://img.test/640/40/a.svg');
  assert.equal(getImageProps({ ...picture, unoptimized: true, loader }).props.src, '/a.jpg');
});
