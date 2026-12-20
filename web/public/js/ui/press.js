// Pointer-down feedback. A pressed control scales to 0.97 (CSS, 90 ms) until the pointer is
// released, leaves or is cancelled. Reduced motion is handled in CSS, so this only toggles a class.
const PRESSED = 'is-pressed';

export function press(node) {
  const down = () => node.classList.add(PRESSED);
  const up = () => node.classList.remove(PRESSED);
  node.addEventListener('pointerdown', down);
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', up);
  node.addEventListener('pointerleave', up);
  return node;
}
