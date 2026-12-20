// Shared placeholder for pages that later tasks replace. It follows the page contract in index.js.
export function mountStub(container, ctx) {
  const node = ctx.ui.stateView({ title: ctx.title, body: ctx.t('page.notReady') });
  container.appendChild(node);
  return {
    unmount() {
      container.replaceChildren();
    },
  };
}
