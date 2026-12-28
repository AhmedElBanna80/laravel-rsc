// Pictures of the right size, pictures made of markup, Markdown with components, and the files
// that search engines ask for. Run with ../run.sh.
import { BASE_URL, check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const get = async (path, headers = {}) => {
  const response = await fetch(BASE_URL + path, { headers });
  return { status: response.status, headers: response.headers, body: Buffer.from(await response.arrayBuffer()) };
};
const image = (url, w, more = '') => `/_image?url=${encodeURIComponent(url)}&w=${w}${more}`;
const webp = { Accept: 'image/avif,image/webp,*/*' };

const browser = await launch();
try {
  {
    const original = await get('/images/dunes.jpg');
    const small = await get(image('/images/dunes.jpg', 640), webp);
    check('smaller, and as WebP', small.headers.get('content-type') === 'image/webp' && small.body.length < original.body.length / 3, `${original.body.length} bytes, now ${small.body.length}`);
    const old = await get(image('/images/dunes.jpg', 640));
    check('as JPEG for a browser without WebP', old.headers.get('content-type') === 'image/jpeg' && old.headers.get('vary').includes('Accept'));
    const again = await get(image('/images/dunes.jpg', 640), { ...webp, 'If-None-Match': small.headers.get('etag') });
    check('not sent again when the browser has it', again.status === 304 && again.body.length === 0, String(again.status));
    const start = performance.now();
    await Promise.all(Array.from({ length: 20 }, () => get(image('/images/dunes.jpg', 640), webp)));
    check('made once', performance.now() - start < 400, `20 more in ${Math.round(performance.now() - start)} ms`);
    const refused = [];
    for (const [url, w, more] of [['/images/dunes.jpg', 641], ['/images/dunes.jpg', 640, '&q=99'], ['/../.env', 640], ['/%2e%2e/.env', 640], ['/images/../../src/main.rs', 640], ['/gone.jpg', 640], ['/scripts/own.js', 640], ['https://example.com/a.jpg', 640], ['//example.com/a.jpg', 640], ['http://169.254.169.254/', 640]]) {
      refused.push((await get(image(url, w, more))).status);
    }
    check('nothing else is given', refused.join() === '400,400,404,404,404,404,400,400,400,400', refused.join());
  }
  {
    const page = await browser.newPage({ viewport: { width: 1000, height: 800 } });
    const problems = watch(page);
    const asked = [];
    page.on('request', (request) => request.url().includes('dunes') && asked.push(new URL(request.url()).searchParams.get('w')));
    await page.goto(BASE_URL + '/pictures');
    await page.waitForFunction(() => [...document.images].every((image) => image.complete && image.naturalWidth > 0));
    const of = (id) => page.locator(id).evaluate((image) => ({ width: image.naturalWidth, src: image.currentSrc, style: image.getAttribute('style') ?? '', shown: image.getBoundingClientRect().width }));
    const [fixed, wide, filled, asItIs] = [await of('#fixed'), await of('#wide'), await of('#filled'), await of('#as-it-is')];
    check('the browser takes the size that it needs', fixed.src.includes('w=384') && wide.src.includes('w=640&q=40'), asked.join());
    check('a filled one is as wide as what is around it', filled.shown > 800 && filled.src.includes('_image'), String(filled.shown));
    check('and one can be left as it is', asItIs.src.endsWith('/images/fjord.jpg'));
    check('the blurred copy is gone when the picture is there', !wide.style.includes('data:'), wide.style.slice(0, 60));
    const html = (await get('/pictures')).body.toString();
    check('it is in the HTML until then', /background-image:url\(&quot;data:image\/png/.test(html) && /src="[^"]*dunes.jpg%3Fv%3D/.test(html));
    check('pictures: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
    const photo = (await get('/photos/1')).body.toString();
    check('the main picture is fetched first', /<link rel="preload" as="image"[^>]*imageSrcSet="[^"]*dunes/i.test(photo), photo.match(/<link rel="preload"[^>]*>/)?.[0].slice(0, 200));
    check('the page names its share picture', /property="og:image"[^>]*content="[^"]*\/photos\/1\/share\.png"|content="[^"]*\/photos\/1\/share\.png"[^>]*property="og:image"/.test(photo));
    const share = await get('/photos/1/share.png');
    check('which is a PNG of 1200 by 630', share.headers.get('content-type') === 'image/png' && share.body.readUInt32BE(16) === 1200 && share.body.readUInt32BE(20) === 630, `${share.body.length} bytes`);
    const white = await page.evaluate(async () => {
      const bitmap = await createImageBitmap(await (await fetch('/photos/1/share.png')).blob());
      const canvas = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d');
      canvas.drawImage(bitmap, 0, 0);
      const { data } = canvas.getImageData(0, 0, bitmap.width, bitmap.height);
      let count = 0;
      for (let index = 0; index < data.length; index += 4) if (data[index] + data[index + 1] + data[index + 2] > 750) count += 1;
      return count;
    });
    check('with its text on the photo', white > 3000, `${white} white pixels`);
    check('and is not there for a photo that is not', (await get('/photos/99/share.png')).status === 404);
    if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/share.png`, share.body);
    await page.close();
  }
  {
    const page = await browser.newPage();
    const problems = watch(page);
    await page.goto(BASE_URL + '/guide');
    await page.waitForFunction(hydrated('.counter'));
    check('Markdown is a server component', (await page.title()) === 'How to take a photo' && (await page.locator('h1').textContent()) === 'How to take a photo' && (await page.locator('strong').textContent()) === '4 photos');
    check('with tables, lists and code', (await page.locator('td').last().getAttribute('align')) === 'center' && (await page.locator('ol li').count()) === 2 && (await page.locator('code.language-rust').textContent()) === 'let light = "<soft>";\n');
    check('and the app’s own heading', (await page.locator('.own-heading').textContent()) === 'Light');
    await page.locator('.counter').click();
    check('a client component in it works', await happens(page.locator('.counter', { hasText: 'Press here 4' }).waitFor({ timeout: 2000 })), await page.locator('.counter').textContent());
    await page.getByRole('link', { name: 'gallery' }).click();
    check('its links are visits', await happens(page.getByRole('heading', { name: 'Photos' }).waitFor({ timeout: 3000 })));
    check('Markdown: no errors or warnings', problems.length === 0, problems.join(' | ').slice(0, 400));
    await page.close();
  }
  {
    const sitemap = await get('/sitemap.xml');
    check('sitemap.xml', sitemap.headers.get('content-type').startsWith('application/xml') && sitemap.body.includes('<loc>http://localhost:8000/photos/1</loc><image:image><image:loc>http://localhost:8000/images/dunes.jpg'), sitemap.body.toString().slice(200, 400));
    const robots = await get('/robots.txt');
    check('robots.txt', robots.body.toString() === 'User-Agent: *\nDisallow: /parts\n\nSitemap: http://localhost:8000/sitemap.xml\n');
    const manifest = await get('/manifest.webmanifest');
    check('manifest.webmanifest', manifest.headers.get('content-type') === 'application/manifest+json' && JSON.parse(manifest.body).name === 'Photos');
  }
} finally {
  await browser.close();
}
finish();
