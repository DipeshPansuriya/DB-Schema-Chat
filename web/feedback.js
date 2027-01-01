// Thumbs on an answer: show() in chat.js calls thumbs() for an answer with SQL; what it returns stands above "Used in this answer".
icons.thumbUp = 'M7 11v9H4v-9zM7 11l4-7c2 0 2.500 1.500 2 3l-.7 3H18a2 2 0 0 1 2 2.300l-1.200 6a2 2 0 0 1-2 1.700H7';
icons.thumbDown = 'M17 13V4h3v9zM17 13l-4 7c-2 0-2.500-1.500-2-3l.7-3H6a2 2 0 0 1-2-2.300l1.200-6a2 2 0 0 1 2-1.700H17';

function thumbs({ id, conversationId, answer, card }) {
  let rating = answer.rating ?? null;
  let busy = false;
  const note = el('p', { className: 'muted', role: 'status' });
  const marks = [['up', 'Good', 'thumbUp'], ['down', 'Not good', 'thumbDown']].map(([value, word, glyph]) =>
    [value, button(word, 'small', glyph, () => press(value))]);
  const draw = () => { for (const [value, node] of marks) node.ariaPressed = String(rating === value); };
  // "This is correct" stands under a first answer that ran, and only until it is pressed.
  const canSave = () => [...card.querySelectorAll('button.primary')].some(b => b.textContent === 'This is correct' && !b.disabled);
  const said = () => {
    if (!rating) return 'Rating removed.';
    if (rating === 'down') return ['Marked not good.', 'Edit the SQL, or ask in other words.'].join(' ');
    return ['Marked good.', canSave() && 'To get this answer again without the AI, press This is correct.'].filter(Boolean).join(' ');
  };
  // The buttons are never turned off: that would take the keyboard away from them.
  async function press(value) {
    if (busy) return;
    busy = true;
    note.textContent = '';
    try {
      const saved = await api('PUT', `/workspaces/${id}/conversations/${conversationId}/messages/${answer.messageId}/rating`,
        { rating: rating === value ? null : value });
      rating = saved.rating;
      draw();
      note.textContent = said();
    } catch {
      note.textContent = 'Not saved. Try again.';
    } finally {
      busy = false;
    }
  }
  draw();
  return el('div', { className: 'rate' },
    el('div', { className: 'toolbar', role: 'group', ariaLabel: 'Was this useful?' },
      el('span', { className: 'muted', ariaHidden: 'true' }, 'Was this useful?'), ...marks.map(([, node]) => node)),
    note);
}
