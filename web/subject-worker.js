"use strict";
// Runs the subject finder away from the page. The program and the model are
// loaded with the first picture, so visitors who never use one do not wait.

let ready;

async function start() {
  const [program, model] = await Promise.all(
    ["subject.wasm", "u2netp.onnx"].map(async (name) => {
      const answer = await fetch(name);
      if (!answer.ok) throw new Error(`${name}: ${answer.status}`);
      return answer.arrayBuffer();
    }),
  );
  const { instance } = await WebAssembly.instantiate(program, {});
  const { exports } = instance;
  const address = exports.model_buffer(model.byteLength);
  new Uint8Array(exports.memory.buffer, address, model.byteLength).set(new Uint8Array(model));
  return exports;
}

onmessage = async ({ data: { id, width, height, pixels } }) => {
  try {
    ready ??= start();
    const exports = await ready;
    // The page has red, green, blue and alpha. The model wants no alpha.
    const address = exports.pixel_buffer(width, height);
    const target = new Uint8Array(exports.memory.buffer, address, width * height * 3);
    for (let from = 0, to = 0; from < pixels.length; from += 4) {
      target[to++] = pixels[from];
      target[to++] = pixels[from + 1];
      target[to++] = pixels[from + 2];
    }
    const found = exports.find_subject(width, height);
    if (!found) throw new Error("the model could not read this picture");
    const mask = new Uint8Array(exports.memory.buffer, found, width * height).slice();
    postMessage({ id, mask }, [mask.buffer]);
  } catch (error) {
    ready = undefined;
    postMessage({ id, error: String(error) });
  }
};
