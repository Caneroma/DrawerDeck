// Tiny DOM helpers. Text is always set with textContent, never innerHTML, and no inline style
// attributes are written (the CSP forbids them). Use classes, or `el.style.setProperty` for
// values that come from data.

export function el(tag, options = {}, ...children) {
  const node = document.createElement(tag);
  if (options.className) node.className = options.className;
  if (options.text !== undefined) node.textContent = options.text;
  if (options.attrs) {
    for (const [name, value] of Object.entries(options.attrs)) {
      if (value === null || value === undefined || value === false) continue;
      node.setAttribute(name, value === true ? '' : String(value));
    }
  }
  if (options.props) Object.assign(node, options.props);
  if (options.on) {
    for (const [type, handler] of Object.entries(options.on)) node.addEventListener(type, handler);
  }
  if (options.vars) {
    for (const [name, value] of Object.entries(options.vars)) node.style.setProperty(name, String(value));
  }
  append(node, children);
  return node;
}

export function append(node, children) {
  for (const child of children.flat()) {
    if (child === null || child === undefined || child === false) continue;
    node.appendChild(typeof child === 'string' || typeof child === 'number' ? document.createTextNode(String(child)) : child);
  }
  return node;
}

export function clear(node) {
  node.replaceChildren();
  return node;
}

export function visuallyHidden(text, tag = 'span') {
  return el(tag, { className: 'visually-hidden', text });
}
