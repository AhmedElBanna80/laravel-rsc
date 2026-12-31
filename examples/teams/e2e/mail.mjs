// Emails are not sent here, but written to the log of the app: see run.sh.
import { existsSync, readdirSync, readFileSync } from 'node:fs';

const LOGS = new URL('../storage/logs/', import.meta.url);

/** The link in the last email to this address. */
export async function linkFor(address) {
  for (let i = 0; i < 50; i++) {
    const last = existsSync(LOGS) && readdirSync(LOGS).filter((name) => name.endsWith('.log')).sort().pop();
    const text = last ? readFileSync(new URL(last, LOGS), 'utf8') : '';
    const email = text.slice(Math.max(0, text.lastIndexOf(`to="${address}"`)));
    const link = /http:\/\/localhost:8000\/invitations\/[^\s"\\<)\]]+/.exec(email)?.[0];
    if (text.includes(address) && link) return link;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`no email to ${address}`);
}
