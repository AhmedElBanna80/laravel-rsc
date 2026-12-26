declare module 'react-server-dom-webpack/client.browser' {
  const client: {
    createFromReadableStream<T>(stream: ReadableStream<Uint8Array>): PromiseLike<T>;
  };
  export default client;
}
