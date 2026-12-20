// An anchored popover list. Keyboard: Enter or Space or ArrowDown opens it, arrows move,
// Home and End jump, Enter selects, Escape or Tab closes and returns focus to the trigger.
import { el, clear } from './dom.js';
import { press } from './press.js';
import { iconElement } from './icons-dom.js';

// options: [{ id, label, swatches?: [css colour] }]. onSelect(id) runs when an option is chosen.
export function dropdown({ label, options, selectedId, onSelect, id = 'dropdown' }) {
  const listId = `${id}-list`;
  const current = options.find((o) => o.id === selectedId) ?? options[0];
  const trigger = press(el('button', {
    className: 'field dropdown-trigger',
    attrs: { type: 'button', 'aria-haspopup': 'listbox', 'aria-expanded': 'false', 'aria-controls': listId, 'aria-label': label },
  }, swatchStrip(current?.swatches), el('span', { className: 'dropdown-value', text: current?.label ?? '' }), iconElement('chevron_down', { className: 'icon dropdown-chevron' })));
  const menu = el('ul', { className: 'menu', attrs: { id: listId, role: 'listbox', 'aria-label': label, hidden: true } });
  const wrapper = el('div', { className: 'dropdown' }, trigger, menu);
  let activeIndex = Math.max(0, options.findIndex((o) => o.id === selectedId));
  let isOpen = false;

  const items = () => [...menu.querySelectorAll('[role="option"]')];
  const focusItem = (index) => {
    const list = items();
    if (list.length === 0) return;
    activeIndex = (index + list.length) % list.length;
    list[activeIndex].focus();
  };

  function open() {
    if (isOpen) return;
    isOpen = true;
    clear(menu);
    options.forEach((option, index) => {
      const selected = option.id === selectedId;
      const row = el('li', {
        className: 'menu-item',
        attrs: { role: 'option', tabindex: '-1', 'aria-selected': selected ? 'true' : 'false', 'data-id': option.id },
        on: {
          click: () => choose(option.id),
          keydown: (event) => {
            if (event.key === 'ArrowDown') { event.preventDefault(); focusItem(index + 1); }
            if (event.key === 'ArrowUp') { event.preventDefault(); focusItem(index - 1); }
            if (event.key === 'Home') { event.preventDefault(); focusItem(0); }
            if (event.key === 'End') { event.preventDefault(); focusItem(options.length - 1); }
            if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); choose(option.id); }
            if (event.key === 'Escape' || event.key === 'Tab') { event.preventDefault(); close(true); }
          },
        },
      }, swatchStrip(option.swatches), el('span', { className: 'menu-label', text: option.label }), selected ? iconElement('check', { className: 'icon menu-check' }) : null);
      menu.appendChild(row);
    });
    menu.hidden = false;
    trigger.setAttribute('aria-expanded', 'true');
    const selectedIndex = options.findIndex((o) => o.id === selectedId);
    focusItem(selectedIndex >= 0 ? selectedIndex : 0);
  }

  function close(returnFocus = false) {
    if (!isOpen) return;
    isOpen = false;
    menu.hidden = true;
    trigger.setAttribute('aria-expanded', 'false');
    if (returnFocus) trigger.focus();
  }

  function choose(id) {
    close(true);
    onSelect(id);
  }

  trigger.addEventListener('click', () => (isOpen ? close(true) : open()));
  trigger.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown' && !isOpen) { event.preventDefault(); open(); }
    if (event.key === 'Escape' && isOpen) { event.preventDefault(); close(true); }
  });
  // Closes on a tap outside. The listener removes itself once the control leaves the page.
  const outside = (event) => {
    if (!wrapper.isConnected) {
      document.removeEventListener('pointerdown', outside);
      return;
    }
    if (isOpen && !wrapper.contains(event.target)) close(false);
  };
  document.addEventListener('pointerdown', outside);

  return { node: wrapper, open, close, get isOpen() { return isOpen; }, get activeIndex() { return activeIndex; } };
}

function swatchStrip(colours = []) {
  if (!colours || colours.length === 0) return null;
  return el('span', { className: 'swatches', attrs: { 'aria-hidden': 'true' } },
    colours.map((colour) => {
      const swatch = el('span', { className: 'swatch' });
      swatch.style.setProperty('--swatch', colour);
      return swatch;
    }));
}
