// Choosing tables: show() in chat.js calls tableChoice() under "What is this about?" and under a draft; askWith(tables) asks in a new chat.
const CHOICE_MOST = 4;

function tableChoice({ answer, free, question, known, askWith }) {
  const asking = answer.status === 'clarify';
  if (!(asking || (free && answer.sql)) || !known.doc.tables.some(t => !t.excluded)) return null;
  const chosen = new Set();
  let rows = [];
  const find = el('input', { type: 'search', autocomplete: 'off' });
  const list = el('ul', { className: 'choice-list' });
  const none = el('p', { className: 'muted', hidden: true }, 'No table matches.');
  const count = el('p', { className: 'muted', role: 'status' });
  const most = el('p', { className: 'muted', hidden: true }, 'Choose up to 4 tables.');
  const ask = button('Ask with these tables', 'small', null, () => askWith([...chosen]));
  const update = () => {
    const full = chosen.size >= CHOICE_MOST;
    for (const row of rows) row.box.disabled = full && !row.box.checked;
    count.textContent = `Chosen: ${chosen.size} of ${CHOICE_MOST}`;
    most.hidden = !full;
    ask.disabled = !chosen.size;
  };
  const filter = () => {
    const typed = find.value.trim().toLowerCase();
    for (const row of rows) row.item.hidden = !row.text.includes(typed);
    none.hidden = rows.some(row => !row.item.hidden);
  };
  find.addEventListener('input', filter);
  // Drawn when the list is opened, so that a table set to "Do not use" meanwhile is gone.
  const draw = () => {
    // The names as the server knows them.
    const tables = known.doc.tables.filter(t => !t.excluded).map(t => ({ name: `${t.schema}.${t.name}`, meaning: t.meaning }));
    for (const name of chosen) if (!tables.some(t => t.name === name)) chosen.delete(name);
    rows = tables.map(({ name, meaning }) => {
      const [label, box] = check(name, chosen.has(name), meaning);
      box.addEventListener('change', () => {
        if (box.checked) chosen.add(name);
        else chosen.delete(name);
        update();
      });
      return { item: el('li', {}, label), box, text: `${name} ${meaning ?? ''}`.toLowerCase() };
    });
    list.replaceChildren(...rows.map(row => row.item));
    filter();
    update();
  };
  const node = el('details', { className: 'choose' },
    el('summary', {}, asking ? 'Or choose the tables' : 'Choose tables and ask again'),
    el('label', { className: 'field' }, el('span', {}, 'Find a table'), find), list, none, count, most, ask);
  node.addEventListener('toggle', () => { if (node.open) draw(); });
  return node;
}
