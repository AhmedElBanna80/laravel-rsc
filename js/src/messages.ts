// The messages of the Language Server Protocol, as they go over a pipe.

export type Message = { id?: number | string | null; method?: string; params?: unknown; result?: unknown; error?: { code: number; message: string } };

export function write(to: NodeJS.WritableStream, message: Message): void {
  const body = JSON.stringify({ jsonrpc: '2.0', ...message });
  to.write(`Content-Length: ${Buffer.byteLength(body)}\r\n\r\n${body}`);
}

/** Calls `hear` with each message, and with nothing for one that is not JSON. */
export function listen(from: NodeJS.ReadableStream, hear: (message: Message | undefined) => void): void {
  let rest: Buffer = Buffer.alloc(0);
  from.on('data', (data: Buffer) => {
    rest = Buffer.concat([rest, data]);
    for (;;) {
      const head = rest.indexOf('\r\n\r\n');
      const length = head < 0 ? undefined : /content-length: *(\d+)/i.exec(rest.toString('latin1', 0, head))?.[1];
      if (length === undefined || rest.length < head + 4 + Number(length)) return;
      const body = rest.toString('utf8', head + 4, head + 4 + Number(length));
      rest = rest.subarray(head + 4 + Number(length));
      let message: Message | undefined;
      try {
        message = JSON.parse(body) as Message;
      } catch {
        // `hear` says so.
      }
      hear(message);
    }
  });
}
