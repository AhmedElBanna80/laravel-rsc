// A page of the gallery through the server of nginx.conf. check.sh starts both.
const response = await fetch(process.argv[2] ?? 'http://localhost:8080/photos/1');
const text = new TextDecoder();
let html = '';
let waited; // What was there while the slow part was still missing.
for await (const bytes of response.body) {
  html += text.decode(bytes, { stream: true });
  if (waited === undefined && html.includes('Reading the camera')) waited = { hasHeading: html.includes('<h2'), isDone: html.includes('</html>') };
}
const results = {
  'the app answers through nginx': response.status === 200,
  'the page has its HTML, and its slow part comes later': waited?.hasHeading === true && !waited.isDone && html.includes('</html>'),
};
for (const [name, pass] of Object.entries(results)) console.log(`${pass ? 'ok  ' : 'FAIL'}  ${name}`);
if (Object.values(results).includes(false)) {
  console.log(response.status, waited, html.slice(0, 300));
  process.exitCode = 1;
}
