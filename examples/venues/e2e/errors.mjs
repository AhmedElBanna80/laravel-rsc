// Slow parts that fail, contained by the app or by <Rsc>, and server content
// inside Inertia's <Deferred>. Run with ../run.sh.
import { BASE_URL, check, finish, happens, hydrated, launch, sees, seesInNext, watch } from './support.mjs';

const DEVELOPMENT = process.env.MODE === 'development';
const SECRET = 'hunter2';
const SLOW = Number(process.env.SLOW_PARTS ?? 1); // A slow computer needs longer for the page itself too.
const browser = await launch();

const text = (page, selector) => page.locator(selector).innerText().catch(() => '');

try {
  for (const visit of [false, true]) {
    const how = visit ? 'navigation' : 'first visit';
    const page = await browser.newPage();
    const problems = watch(page);
    // The request that brought the slow parts, to make it once more.
    let request;
    page.on('request', (made) => {
      if (made.url().includes('/failures') && (!visit || made.headers()['x-inertia'])) request ??= made;
    });
    // The parts fail until this moment. The check says itself when that is.
    const until = Date.now() + 3_600_000;
    if (visit) {
      await page.goto(BASE_URL + '/');
      await page.waitForFunction(hydrated('a')); // Before that, a click loads a document.
      await page.getByRole('link', { name: 'Failures' }).click();
    } else {
      const response = await page.goto(`${BASE_URL}/failures?until=${until}`);
      check(`${how}: the page itself is fine`, response.status() === 200);
    }
    const alert = page.locator('#contained [role=alert]');
    check(`${how}: the app's boundary shows the failure in its place`, await happens(alert.waitFor({ timeout: 5000 * SLOW })));
    check(`${how}: what is around that part stays`, (await text(page, '#contained h2')) === 'Contained' && (await page.locator('#contained .favorite').count()) === 1);
    const codes = [];
    for (const place of ['#contained', '#fallback']) codes.push((await text(page, place)).match(/Code (\w{10})\./)?.[1]);
    check(`${how}: each failure has an id`, codes[0] !== undefined && codes[1] !== undefined && codes[0] !== codes[1], codes.join());
    check(`${how}: without a boundary of its own, errorFallback replaces the content`, (await page.locator('#fallback .error').count()) === 1 && (await page.locator('#fallback .card').count()) === 0);
    const bare = await text(page, '#bare');
    if (DEVELOPMENT) {
      check(`${how}: details are shown while you develop`, bare.includes(SECRET) && /in \w+ \([\w\/]+\.rsx:\d+\)/.test(bare) && (await text(page, '#contained .details')).includes(SECRET), bare);
    } else {
      check(`${how}: without errorFallback there is nothing`, bare.trim() === '', bare);
      const answer = await (await page.request.get(request.url(), { headers: await request.allHeaders() })).text();
      const sent = answer + (await page.content()) + problems.join('');
      check(`${how}: no details reach the browser`, answer.split('digest').length === 4 && !sent.includes(SECRET), answer.slice(0, 200));
    }
    await page.locator('.fragile').click();
    const again = page.locator('#fragile [role=alert] button');
    check(`${how}: a client component that fails is contained too`, await happens(again.waitFor({ timeout: 3000 * SLOW })));
    await again.click();
    check(`${how}: trying again brings it back, though the server sends the same`, await happens(page.locator('.fragile').waitFor({ timeout: 3000 * SLOW })));
    if (!visit) {
      await page.locator('.layout-counter').click();
      await page.locator('#contained .favorite').click();
      const favorite = await page.locator('#contained .favorite').innerText();
      await alert.getByRole('button').click();
      await page.waitForTimeout(1200);
      check('trying again too early: still the failure', (await alert.count()) === 1);
      await page.route('**/failures?*', async (route) => {
        const response = await route.fetch({ url: route.request().url().replace(`until=${until}`, 'until=0') });
        // For the browser it is the same address, as when time has passed.
        await route.fulfill({ response, body: (await response.text()).replaceAll('until=0', `until=${until}`) });
      });
      await alert.getByRole('button').click();
      check('trying again: the part is shown', await happens(page.locator('#contained .rating').waitFor({ timeout: 5000 * SLOW })));
      check('trying again: the other content is back too', await happens(page.locator('#fallback .rating').waitFor({ timeout: 5000 * SLOW })));
      check('trying again: state around it stays', (await text(page, '.layout-counter')) === 'Layout clicks: 1' && (await page.locator('#contained .favorite').innerText()) === favorite);
    }
    await page.close();
  }

  for (const visit of [false, true]) {
    const how = visit ? 'navigation' : 'first visit';
    const page = await browser.newPage();
    const problems = watch(page);
    let fallback;
    if (visit) {
      await page.goto(BASE_URL + '/');
      await page.waitForFunction(hydrated('a')); // Before that, a click loads a document.
      fallback = await sees(page, 'p', 'Loading the venue…');
      await page.getByRole('link', { name: 'Deferred' }).click();
    } else {
      fallback = await seesInNext(page, 'p', 'Loading the venue…');
      await page.goto(BASE_URL + '/deferred-content');
    }
    check(`<Deferred>, ${how}: its fallback comes first`, await fallback());
    check(`<Deferred>, ${how}: then all of the content`, await happens(page.locator('#venue .rating:not(.muted)').waitFor({ timeout: 5000 * SLOW })));
    const favorite = page.locator('#venue .favorite');
    const before = await favorite.innerText();
    await favorite.click();
    check(`<Deferred>, ${how}: client components in it work`, (await favorite.innerText()) !== before);
    check(`<Deferred>, ${how}: content that fails shows \`rescue\``, await happens(page.locator('#broken .error').waitFor({ timeout: 3000 * SLOW })));
    check(`<Deferred>, ${how}: no errors or warnings`, problems.length === 0, problems.join(' | ').slice(0, 300));
    await page.close();
  }
} finally {
  await browser.close();
}
finish();
