import { DecodeWorker, initSync } from "./mosaic_web.js";

// The first message is the compiled module, answered with null once ready; each one after is a job, answered when it has a result.
let decoder: DecodeWorker | null = null;

addEventListener("message", (e: MessageEvent<WebAssembly.Module | Uint8Array>) => {
  if (decoder === null) {
    initSync({ module: e.data as WebAssembly.Module });
    decoder = new DecodeWorker();
    postMessage(null);
    return;
  }
  const done = decoder.run(e.data as Uint8Array);
  if (done !== undefined) postMessage(done, { transfer: [done.buffer] });
});
