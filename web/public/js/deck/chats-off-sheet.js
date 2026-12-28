// The words of why no AI chat shows on this phone or tablet, in a sheet. The row's "AI chats" cell and the tablet's "AI chats"
// section open it when no program's chats can show here (offLineOf in deck/chats-model.js). The words are chatOffWords.
import { h, button, sheet } from '../look/core.js';
import { chatOffWords } from './chats-model.js';

/** Opens the sheet in `root` with the words for the store's programs and right. Returns the close() of the sheet. */
export function openChatsOffSheet({ root, store }) {
  const { chatPrograms, chatsRight } = store.getState();
  const words = chatOffWords(chatPrograms, chatsRight) ?? { head: '', body: '' };
  const body = h('div', { class: 'cs-body' }, h('b', {}, words.head), h('p', {}, words.body), button({ label: 'Close', tap: () => close() }));
  const close = sheet(root, 'AI chats', body);
  return close;
}
