// The camera of "Scan code" (join/camera.js) with fakes: the browser's answers come when the test says so. Each
// start asks the browser once at a time, and a stream that is not used is stopped at once, so the camera never
// stays on behind the page.
import { test } from "node:test";
import assert from "node:assert/strict";

import { createCamera } from "../../public/js/join/camera.js";

function deferred() {
  let resolve, reject;
  const promise = new Promise((res, rej) => { resolve = res; reject = rej; });
  return { promise, resolve, reject };
}

function fakeStream(name) {
  const stream = {
    name,
    stopped: 0,
    getTracks() {
      return [{ stop: () => { stream.stopped += 1; } }];
    },
  };
  return stream;
}

function setup() {
  const requests = [];
  const listeners = {};
  const doc = {
    hidden: false,
    createElement: () => ({ getContext: () => ({ drawImage() {}, getImageData: () => ({ data: [] }) }) }),
    addEventListener: (type, fn) => { listeners[type] = fn; },
  };
  const video = { srcObject: null, videoWidth: 0, videoHeight: 0, readyState: 0, play: async () => {} };
  const nav = {
    mediaDevices: {
      getUserMedia: () => {
        const request = deferred();
        requests.push(request);
        return request.promise;
      },
    },
  };
  const failures = [];
  const camera = createCamera({
    video,
    nav,
    doc,
    win: { addEventListener() {} },
    onCode: () => "keep",
    onFail: (name) => failures.push(name),
    read: () => null,
    schedule: () => 0,
  });
  const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
  const hide = () => { doc.hidden = true; listeners.visibilitychange?.(); };
  const show = () => { doc.hidden = false; listeners.visibilitychange?.(); };
  return { camera, requests, video, failures, flush, hide, show };
}

test("while the browser still asks, a second start does not ask again", async () => {
  const { camera, requests, flush } = setup();
  camera.start();
  camera.start();
  camera.start();
  await flush();
  assert.equal(requests.length, 1);
});

test("a late answer to a request that was stopped and started again is used once, and nothing is left on", async () => {
  const { camera, requests, video, flush } = setup();
  camera.start();
  camera.stop();
  camera.start();
  assert.equal(requests.length, 1, "one request is still in flight");
  const first = fakeStream("first");
  requests[0].resolve(first);
  await flush();
  assert.equal(video.srcObject, first);
  assert.equal(first.stopped, 0);
  assert.equal(camera.running, true);
  camera.stop();
  assert.equal(first.stopped, 1);
});

test("an answer that comes after Cancel is stopped at once and never shown", async () => {
  const { camera, requests, video, flush } = setup();
  camera.start();
  camera.stop();
  const late = fakeStream("late");
  requests[0].resolve(late);
  await flush();
  assert.equal(late.stopped, 1);
  assert.equal(video.srcObject, null);
  assert.equal(camera.running, false);
  assert.equal(camera.wanted, false);
});

test("a page in the background when the answer comes: the stream is stopped, and a new request comes when the page is back", async () => {
  const { camera, requests, hide, show, flush } = setup();
  camera.start();
  hide();
  const background = fakeStream("background");
  requests[0].resolve(background);
  await flush();
  assert.equal(background.stopped, 1);
  assert.equal(camera.running, false);
  show();
  assert.equal(requests.length, 2, "the scan goes on when the page is back");
  const back = fakeStream("back");
  requests[1].resolve(back);
  await flush();
  assert.equal(back.stopped, 0);
  assert.equal(camera.running, true);
});

test("a refused camera tells the page once, and only while a scan is wanted", async () => {
  const { camera, requests, failures, flush } = setup();
  camera.start();
  requests[0].reject({ name: "NotAllowedError" });
  await flush();
  assert.deepEqual(failures, ["NotAllowedError"]);
  assert.equal(camera.wanted, false);

  camera.start();
  camera.stop();
  requests[1].reject({ name: "NotFoundError" });
  await flush();
  assert.deepEqual(failures, ["NotAllowedError"], "a stopped scan does not report a failure");
});
