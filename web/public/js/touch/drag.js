// Drag holds the PC's left button down until it is let go. Each press is answered by exactly one
// release: letGo() sends it, and lost() drops the state without sending, because a lost connection
// already lets the PC release the button. `changed` runs after every change of state, so the page
// shows it whichever way it came about. Pure: the caller passes what press, release and changed do.

export function createDrag({ press, release, changed = () => {} }) {
  let held = false;
  const set = (on, send) => {
    held = on;
    send?.();
    changed();
  };
  const letGo = () => {
    if (held) set(false, release);
  };
  return {
    on: () => held,
    toggle() {
      if (held) letGo();
      else set(true, press);
    },
    letGo,
    lost() {
      if (held) set(false);
    },
  };
}
