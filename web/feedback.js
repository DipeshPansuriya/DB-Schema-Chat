// Thumbs on an answer: answerCard() calls thumbs() for an answer with SQL. `keep` holds "This is correct", in Details;
// `openKeep` opens it.
function thumbs({ id, conversationId, answer, keep, openKeep }) {
  let rating = answer.rating ?? null;
  let busy = false;
  const note = el('p', { className: 'muted small', role: 'status' });
  const marks = [['up', 'Good'], ['down', 'Not good']].map(([value, word]) => {
    const mark = button('', 'ghost results-icon', value, () => press(value));
    mark.ariaLabel = mark.title = word;
    return [value, mark];
  });
  const draw = () => { for (const [value, node] of marks) node.ariaPressed = String(rating === value); };
  // "This is correct" is offered for a first answer that ran, and only until it is pressed.
  const canSave = () => [...keep.querySelectorAll('button')].some(b => b.textContent === 'This is correct' && !b.disabled);
  const said = () => {
    if (!rating) return ['Rating removed.'];
    if (rating === 'down') return [['Marked not good.', 'Edit the SQL, or ask in other words.'].join(' ')];
    if (!canSave()) return ['Marked good.'];
    return [['Marked good.', 'To get this answer again without the AI, press This is correct.'].join(' '),
      ' ', button('Show it', 'ghost small', null, openKeep)];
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
      note.replaceChildren(...said());
    } catch {
      note.textContent = 'Not saved. Try again.';
    } finally {
      busy = false;
    }
  }
  draw();
  return el('div', { className: 'rate' },
    el('div', { className: 'toolbar', role: 'group', ariaLabel: 'Was this useful?' }, ...marks.map(([, node]) => node)),
    note);
}
