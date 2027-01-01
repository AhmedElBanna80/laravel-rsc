// The answer of a language model, shown while it is written. The model here is a stand-in that speaks as Ollama does.
import { createServer } from 'node:http';

import { accessible, BASE_URL, check, finish, happens, hydrated, launch, watch } from '../../venues/e2e/support.mjs';

const WORDS = 40;
/** For each question: how many words the model has written, and whether the app cut it off. */
const asked = [];
const model = createServer(async (request, response) => {
  // Some programs look at every port that opens.
  if (request.method !== 'POST') return void response.writeHead(404).end();
  let body = '';
  for await (const part of request) body += part;
  const question = JSON.parse(body).messages.at(-1).content;
  const answer = { question, written: 0, cut: false };
  asked.push(answer);
  if (question.includes('nothing')) return void response.writeHead(400).end('{"error":{"message":"no such model"}}');
  response.on('close', () => (answer.cut = !response.writableEnded));
  response.writeHead(200, { 'Content-Type': 'text/event-stream' });
  const say = (delta, finish_reason = null) => response.write(`data: ${JSON.stringify({ id: '1', object: 'chat.completion.chunk', model: 'test', choices: [{ index: 0, delta, finish_reason }] })}\n\n`);
  const words = question === 'Short' ? 3 : WORDS;
  while (answer.written < words && !answer.cut) {
    say({ content: `word${++answer.written} ` });
    await new Promise((done) => setTimeout(done, 100));
  }
  say({}, words === WORDS ? 'stop' : 'length');
  response.end('data: [DONE]\n\n');
});
await new Promise((done) => model.listen(Number(new URL(process.env.OLLAMA_URL).port), '127.0.0.1', done));

const browser = await launch();
try {
  const page = await browser.newPage();
  const problems = watch(page);
  const answer = page.locator('.answer:visible');
  const words = async () => ((await answer.textContent()).match(/word\d+/g) ?? []).length;
  const ask = async (question) => {
    await page.locator('main:visible').getByLabel('Question').fill(question);
    await page.locator('main:visible').getByRole('button', { name: 'Ask' }).click();
  };
  const all = () => happens(page.waitForFunction((last) => [...document.querySelectorAll('.answer')].some((p) => p.checkVisibility() && p.textContent.includes(last)), `word${WORDS} `, { timeout: 15_000 }));
  /** How the text grows, until all of it is there. */
  const growth = async () => {
    const seen = [];
    for (let time = 0; time < 200 && seen.at(-1) !== WORDS; time++) {
      const now = await words();
      if (now !== (seen.at(-1) ?? 0)) seen.push(now);
      await page.waitForTimeout(50);
    }
    return seen;
  };
  const whole = Array.from({ length: WORDS }, (_, at) => `word${at + 1} `).join('').trim();

  await page.goto(`${BASE_URL}/ask`);
  await page.waitForFunction(hydrated('input'));
  check('nothing is asked before there is a question', asked.length === 0);
  await ask('One');
  await answer.waitFor();
  const visit = await growth();
  check('an answer is shown while it is written', visit.length >= 5, visit.join(' '));
  check('all of it, in order', (await answer.textContent()).trim() === whole);
  check('asked once', asked.length === 1, asked.map(({ question }) => question).join());

  await ask('Two');
  await page.waitForFunction(() => [...document.querySelectorAll('.answer')].some((p) => p.checkVisibility() && /word2 /.test(p.textContent) && !/word30 /.test(p.textContent)));
  await page.locator('main:visible').getByRole('link', { name: 'All movies' }).click();
  await page.getByRole('heading', { name: 'Movies', exact: true }).waitFor();
  for (let time = 0; time < 40 && !asked[1].cut; time++) await page.waitForTimeout(50);
  check('leaving the page stops the model', asked[1].cut && asked[1].written < WORDS, `${asked[1].written} words`);

  const other = await browser.newPage();
  const others = watch(other);
  await other.goto(`${BASE_URL}/ask?question=Three`, { waitUntil: 'commit' });
  await other.waitForFunction(() => /word2 /.test(document.querySelector('.answer')?.textContent));
  const early = await other.evaluate(() => document.readyState);
  check('a first visit shows it while it is written too', early === 'loading', early);
  await other.close();
  for (let time = 0; time < 40 && !asked[2].cut; time++) await page.waitForTimeout(50);
  check('closing the tab stops the model', asked[2].cut && asked[2].written < WORDS, `${asked[2].written} words`);

  await page.goto(`${BASE_URL}/ask?question=One`);
  await page.waitForFunction(hydrated('input'));
  check('an answer that was written before is there at once', (await all()) && asked.length === 3);

  for (let time = 0; time < 2; time++) {
    await page.goto(`${BASE_URL}/ask?question=Short`);
    await page.waitForFunction(hydrated('input'));
    await page.waitForFunction(() => /word3 /.test(document.querySelector('.answer')?.textContent));
  }
  check('an answer that the model could not end is not kept', asked.length === 5, `asked ${asked.length} times`);

  const found = [...problems, ...others];
  check('no errors or warnings', found.length === 0, found.join(' | ').slice(0, 500));
  await ask('nothing');
  check('a model that fails: the page says so, and offers to ask again', await happens(page.getByRole('alert').getByRole('button', { name: 'Try again' }).waitFor()));
  await accessible(page, 'the box for an error');
} finally {
  await browser.close();
  model.close();
}
finish();
