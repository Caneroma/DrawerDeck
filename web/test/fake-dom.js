// A small fake DOM and a fake clock for the tests of the page's pieces (not a test file: node --test runs *.test.js only).

export class FakeEl {
  constructor(tag) {
    this.tagName = String(tag).toUpperCase();
    this.cls = new Set();
    this.attrs = {};
    this.listeners = {};
    this.dataset = {};
    this.style = { setProperty() {} };
    this.children = [];
    this.parent = null;
    this.hidden = false;
    this.text = '';
    this.rect = { top: 0, bottom: 0, left: 0, right: 0 };
    this.classList = {
      add: (...n) => n.forEach((c) => this.cls.add(c)),
      remove: (...n) => n.forEach((c) => this.cls.delete(c)),
      toggle: (c, force) => { const on = force ?? !this.cls.has(c); if (on) this.cls.add(c); else this.cls.delete(c); return on; },
      contains: (c) => this.cls.has(c),
    };
  }
  get className() { return [...this.cls].join(' '); }
  set className(v) { this.cls = new Set(String(v).split(/\s+/).filter(Boolean)); }
  get textContent() { return this.text + this.children.map((c) => (c instanceof FakeEl ? c.textContent : String(c))).join(''); }
  set textContent(v) { this.text = String(v); this.children = []; }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return this.attrs[k] ?? null; }
  append(...kids) { kids.flat().forEach((k) => { if (k == null || k === false) return; if (k instanceof FakeEl) k.parent = this; this.children.push(k); }); }
  replaceChildren(...kids) { this.children.forEach((c) => { if (c instanceof FakeEl) c.parent = null; }); this.children = []; this.append(...kids); }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
  dispatch(type, ev = {}) { (this.listeners[type] ?? []).forEach((fn) => fn({ target: this, ...ev })); }
  contains(node) { for (let n = node; n; n = n.parent) if (n === this) return true; return false; }
  getBoundingClientRect() { return this.rect; }
  querySelector(sel) {
    const cls = sel.replace(/^\./, '');
    for (const c of this.children) { if (!(c instanceof FakeEl)) continue; if (c.cls.has(cls)) return c; const f = c.querySelector(sel); if (f) return f; }
    return null;
  }
  querySelectorAll() { return []; }
  remove() { this.parent?.children.splice(this.parent.children.indexOf(this), 1); }
}
export const fakeDocument = { createElement: (tag) => new FakeEl(tag), activeElement: null };

export function fakeClock() {
  let now = 0, id = 0;
  const queue = new Map();
  return {
    setTimeout(fn, ms) { id += 1; queue.set(id, { at: now + ms, fn }); return id; },
    clearTimeout(i) { queue.delete(i); },
    advance(ms) {
      const end = now + ms;
      for (;;) {
        const due = [...queue].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
        if (!due) break;
        queue.delete(due[0]);
        now = due[1].at;
        due[1].fn();
      }
      now = end;
    },
  };
}

