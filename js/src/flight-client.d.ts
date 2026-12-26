declare module 'react-server-dom-webpack/client.browser' {
  const client: {
    createFromReadableStream<T>(
      stream: ReadableStream<Uint8Array>,
      options: { callServer: (id: string, args: unknown[]) => Promise<unknown> },
    ): PromiseLike<T>;
  };
  export default client;
}

declare module 'react-server-dom-webpack/client.edge' {
  const client: {
    createFromReadableStream<T>(
      stream: ReadableStream<Uint8Array>,
      options: { serverConsumerManifest: { moduleMap: null; moduleLoading: null; serverModuleMap: object } },
    ): PromiseLike<T>;
  };
  export default client;
}
