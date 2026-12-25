// The phone's pictures that are not in the page set: each is asked of the PC once, kept, and a missing
// name shows a star. Tested with a fake request, so no PC is needed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createPictures, fileOf, pathsOf } from '../../public/js/look/pictures.js';
import { ICONS } from '../../public/js/look/icons.js';

const svg = (paths) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="currentColor">${paths.map((d) => `<path d="${d}"/>`).join('')}</svg>`;
const ONE = 'M0,0H256V256H0Z';
const TWO = 'M10,10H20V20H10Z';

// A request that answers from `answers(file)`: a response object, or an Error to reject with.
function fakeRequest(answers) {
  const asked = [];
  const request = async (file) => {
    asked.push(file);
    const answer = answers(file);
    if (answer instanceof Error) throw answer;
    return { status: answer.status, ok: answer.status >= 200 && answer.status < 300, text: async () => answer.body ?? '' };
  };
  return { request, asked };
}

// Lets the requests that are out finish.
const settle = () => new Promise((done) => setTimeout(done, 0));

test('fileOf: a name is its file; an outline is the outline file; anything else has none', () => {
  assert.equal(fileOf('cow'), 'cow.svg');
  assert.equal(fileOf('youtube-logo'), 'youtube-logo.svg');
  assert.equal(fileOf('cow:o'), 'cow.outline.svg');
  for (const bad of ['', 'Cow', 'a b', '../x', 'cow:x', 'cow--x', '-cow', 'cow-', 'cow.svg', ':cow']) {
    assert.equal(fileOf(bad), null, bad);
  }
});

test('pathsOf: only an SVG whose content is path elements with path data', () => {
  assert.equal(pathsOf(svg([ONE, TWO])), `<path d="${ONE}"/><path d="${TWO}"/>`);
  const refused = [
    '<script>alert(1)</script>',
    svg([ONE]).replace('</svg>', '<rect width="1" height="1"/></svg>'),
    svg(['M0,0<script>']),
    svg(['M0,0 javascript:Z']),
    `<svg viewBox="0 0 1 1"><path d="${ONE}" onload="x()"/></svg>`,
    '',
  ];
  for (const text of refused) assert.equal(pathsOf(text), null, text.slice(0, 60));
});

test('a picture of the page set is drawn at once and never asked of the PC', () => {
  const { request, asked } = fakeRequest(() => ({ status: 404 }));
  const pictures = createPictures({ request });
  assert.equal(pictures.markupOf('globe'), ICONS.globe);
  assert.equal(pictures.markupOf('globe:o'), ICONS['globe:o']);
  assert.deepEqual(asked, []);
});

test('a picture outside the page set is asked once, then kept', async () => {
  const { request, asked } = fakeRequest(() => ({ status: 200, body: svg([ONE, TWO]) }));
  const arrived = [];
  const pictures = createPictures({ request, arrived: (name) => arrived.push(name) });
  assert.equal(pictures.markupOf('cow'), null, 'nothing yet: the name shows');
  assert.equal(pictures.markupOf('cow'), null, 'still on its way: not asked again');
  await settle();
  assert.deepEqual(asked, ['cow.svg']);
  assert.equal(pictures.markupOf('cow'), `<path d="${ONE}"/><path d="${TWO}"/>`);
  assert.equal(pictures.markupOf('cow'), `<path d="${ONE}"/><path d="${TWO}"/>`);
  assert.deepEqual(asked, ['cow.svg'], 'kept: asked once and only once');
  assert.deepEqual(arrived, ['cow'], 'the page is told when it arrives');
});

test('an outline is asked as its own file', async () => {
  const { request, asked } = fakeRequest(() => ({ status: 200, body: svg([ONE]) }));
  const pictures = createPictures({ request });
  pictures.markupOf('cow:o');
  await settle();
  assert.deepEqual(asked, ['cow.outline.svg']);
  assert.equal(pictures.markupOf('cow:o'), `<path d="${ONE}"/>`);
});

test('a name the PC does not have (404) shows a star and is not asked again', async () => {
  const { request, asked } = fakeRequest(() => ({ status: 404 }));
  const pictures = createPictures({ request });
  pictures.markupOf('no-such-picture');
  await settle();
  assert.equal(pictures.markupOf('no-such-picture'), ICONS.star);
  assert.equal(pictures.markupOf('no-such-picture'), ICONS.star);
  assert.deepEqual(asked, ['no-such-picture.svg']);
});

test('without a connection the name shows and the PC is not asked again and again', async () => {
  let calls = 0;
  const request = async () => { calls += 1; throw new TypeError('network down'); };
  const pictures = createPictures({ request });
  for (let i = 0; i < 5; i += 1) assert.equal(pictures.markupOf('cow'), null);
  await settle();
  for (let i = 0; i < 5; i += 1) assert.equal(pictures.markupOf('cow'), null);
  assert.equal(calls, 1);
});

test('after the connection is back, retry asks again for the pictures that failed', async () => {
  let up = false;
  const asked = [];
  const request = async (file) => {
    asked.push(file);
    if (!up) throw new TypeError('network down');
    return { status: 200, ok: true, text: async () => svg([ONE]) };
  };
  const pictures = createPictures({ request });
  pictures.markupOf('cow');
  await settle();
  up = true;
  pictures.retry();
  assert.equal(pictures.markupOf('cow'), null, 'asked again, still on its way');
  await settle();
  assert.equal(pictures.markupOf('cow'), `<path d="${ONE}"/>`);
  assert.deepEqual(asked, ['cow.svg', 'cow.svg']);
});

test('a reply that is not a picture never shows a wrong one and is not asked again', async () => {
  const { request, asked } = fakeRequest(() => ({ status: 200, body: '<svg><script>x</script></svg>' }));
  const pictures = createPictures({ request });
  pictures.markupOf('cow');
  await settle();
  assert.equal(pictures.markupOf('cow'), null);
  assert.equal(pictures.markupOf('cow'), null);
  assert.deepEqual(asked, ['cow.svg']);
});

test('a name that is not a name shows a star without any request', () => {
  const { request, asked } = fakeRequest(() => ({ status: 200, body: svg([ONE]) }));
  const pictures = createPictures({ request });
  assert.equal(pictures.markupOf('Cow'), ICONS.star);
  assert.equal(pictures.markupOf('a b'), ICONS.star);
  assert.deepEqual(asked, []);
});

test('an object property name is not a page picture', async () => {
  const { request, asked } = fakeRequest(() => ({ status: 404 }));
  const pictures = createPictures({ request });
  assert.equal(pictures.markupOf('constructor'), null);
  await settle();
  assert.deepEqual(asked, ['constructor.svg']);
});
