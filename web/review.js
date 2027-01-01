// The kind of source behind a description: of a table, a column or a glossary word.
// `file` is kept for a text read from a file; older documents have none.
function sourceLabel(origin, meaning, workspace, file) {
  if (!meaning) return 'No description yet';
  if (origin === 'user') return 'You typed this';
  if (file) return `From the file ${file}`;
  if (!origin) return workspace.schemaSource === 'file' ? 'Comment in the schema file' : 'Comment in the database';
  return 'From an uploaded file';
}

function joinLabel(origin, file) {
  const kind = origin === 'fk' ? 'Foreign key' : origin === 'diagram' || origin === 'inferred' ? 'Guess from a diagram' : null;
  if (kind) return file ? `${kind}, from the file ${file}` : kind;
  if (origin === 'user') return 'You typed this';
  return file ? `From the file ${file}` : 'From an uploaded file';
}

// Changes on a screen that are not saved. The screen that has them sets the check; `route` takes it away.
const editState = { unsaved: null };
const mayLeave = () => !editState.unsaved?.() || confirm('You have changes that are not saved. Leave without saving?');

// New tables of a connected database, read from the knowledge screen. The result is said above the screen drawn anew.
function readDatabaseAgain(id) {
  const status = el('div', { role: 'status' });
  const read = button('Read the database again', 'small', null, async () => {
    if (!mayLeave()) return;
    read.disabled = true;
    status.replaceChildren(el('span', { className: 'spinner', ariaHidden: 'true' }), 'Working...');
    try {
      const summary = await api('POST', `/workspaces/${id}/introspect`);
      newsState.text = [`${summary.tables} tables and ${summary.joins} joins read.`, changes(summary.differences)];
      await route();
    } catch (error) {
      status.replaceChildren(formError(error));
      read.disabled = false;
    }
  });
  return card('New tables in the database?', el('div', { className: 'actions' }, read, status));
}

async function review(view, id) {
  const own = api('GET', `/workspaces/${id}`);
  const [{ version, doc }, saved, workspace] = await Promise.all(
    [api('GET', `/workspaces/${id}/knowledge`), connectionOf(id, own), own]);
  let current = version;
  let dirty = false;
  await setupSteps(view, id, 'review');
  view.append(head('What the app knows', 'Correct anything that is wrong, then save.'));
  view.append(el('p', { className: 'muted' }, '"Do not use" keeps a table or column out of questions in this workspace. It does not cover database views that read it, and it does not change what the database account can read. To protect data, do not grant it to that account.'));
  view.append(notRead(saved) || '');
  if (saved && workspace.hasConnection) view.append(readDatabaseAgain(id));
  if (fromFile(workspace) && takesSchemaFile()) view.append(el('p', {}, el('a', { href: `#/w/${id}/connect` }, 'Add tables from a file')));
  if (!doc.tables.length) {
    view.append(el('p', { className: 'empty' }, 'No tables yet. ',
      !saved && el('a', { href: `#/w/${id}/connect` }, takesSchemaFile() ? 'Connect a database or add a schema file first.' : 'Connect a database first.')));
    return;
  }
  const edits = [];
  const shows = []; // bring the screen up to what was saved
  const removed = new Set();
  // The line under a description: where its text came from, as stored.
  const source = text => {
    const node = el('small', { className: 'source' });
    const show = () => { node.textContent = text(); };
    show();
    shows.push(show);
    return node;
  };
  const bind = (label, target, key) => {
    const [row, input] = field(label, { value: target[key] });
    row.append(source(() => sourceLabel(target.origin, target[key], workspace, target.file)));
    edits.push(() => {
      if (input.value !== target[key]) { target[key] = input.value; target.origin = 'user'; }
    });
    return row;
  };
  const exclude = (target, label) => {
    const [row, input] = check(label, target.excluded);
    edits.push(() => { target.excluded = input.checked; });
    return row;
  };
  const excludedMark = target => {
    const mark = badge('Excluded', 'warn');
    const show = () => { mark.hidden = !target.excluded; };
    show();
    shows.push(show);
    return mark;
  };
  const column = c => {
    const meaning = el('input', { value: c.meaning, placeholder: 'What does this column mean?', ariaLabel: `Meaning of ${c.name}` });
    edits.push(() => {
      if (meaning.value !== c.meaning) { c.meaning = meaning.value; c.origin = 'user'; }
    });
    return el('div', { className: 'column' },
      el('div', { className: 'name' }, el('code', {}, c.name), el('small', {}, c.type), c.pk && badge('key', 'accent'), excludedMark(c)),
      el('div', {}, meaning, source(() => sourceLabel(c.origin, c.meaning, workspace, c.file))), exclude(c, 'Do not use'));
  };
  const summaryText = t => {
    const node = el('small', {});
    const show = () => { node.textContent = t.meaning || 'No description yet'; };
    show();
    shows.push(show);
    return node;
  };
  // The table map (tablemap.js); without one this screen is as before.
  const map = tableMap(doc, workspace, table => openTable(table));
  if (map) shows.push(() => map.redraw());
  const tables = doc.tables.map(t => el('details', { className: 'card table-card' },
    el('summary', {}, el('span', { className: 'grow' }, el('code', {}, `${t.schema}.${t.name}`),
      summaryText(t)),
      excludedMark(t), badge(`${t.columns.length} columns`)),
    map && button('Show on map', 'ghost small', null, () => map.show(t)),
    el('div', { className: 'grid' }, bind('Meaning', t, 'meaning'), bind('Usage', t, 'usage')),
    exclude(t, 'Do not use in questions'),
    el('h3', {}, 'Columns'), ...t.columns.map(column)));
  const find = el('input', { type: 'search', placeholder: 'Search tables', ariaLabel: 'Search tables' });
  let onlyBare = false;
  const filter = () => doc.tables.forEach((t, i) => {
    tables[i].hidden = (onlyBare && !!t.meaning) || !`${t.schema}.${t.name} ${t.meaning}`.toLowerCase().includes(find.value.toLowerCase());
  });
  find.addEventListener('input', filter);
  const bareOnly = button('', 'chip', null, () => {
    onlyBare = !onlyBare;
    bareOnly.setAttribute('aria-pressed', String(onlyBare));
    filter();
  });
  bareOnly.setAttribute('aria-pressed', 'false');
  // From the map: the table's card in the list, shown again if the search or the filter hid it.
  const openTable = ({ schema, name }) => {
    const at = doc.tables.findIndex(t => t.schema === schema && t.name === name);
    if (at < 0) return;
    if (tables[at].hidden) {
      find.value = '';
      onlyBare = false;
      bareOnly.setAttribute('aria-pressed', 'false');
      filter();
    }
    tables[at].open = true;
    tables[at].querySelector('summary').focus();
  };
  const countBare = () => {
    const bare = doc.tables.filter(t => !t.meaning).length;
    bareOnly.textContent = `Show tables without a description (${bare})`;
    filter();
  };
  shows.push(countBare);
  find.addEventListener('keydown', event => { if (event.key === 'Enter') event.preventDefault(); });
  const noJoins = () => el('p', { className: 'muted' }, 'No joins found.');
  const joins = doc.joins.map(j => {
    const [confirmRow, input] = check('Confirmed', j.confirmed);
    const [removeRow, remove] = check('Remove', false);
    const from = badge(joinLabel(j.origin, j.file));
    const [wrongRow, wrong] = check('This join is wrong', j.excluded);
    const mark = badge('Not used in questions', 'warn');
    const say = () => { mark.hidden = !wrong.checked; };
    wrong.addEventListener('change', say);
    say();
    const row = el('li', { ariaLabel: `${j.from} to ${j.to}` },
      el('span', { className: 'grow' }, el('code', {}, j.from), ' to ', el('code', {}, j.to)),
      from, mark,
      wrongRow, confirmRow, j.origin !== 'fk' && removeRow);
    edits.push(() => {
      j.confirmed = input.checked;
      j.excluded = wrong.checked;
      if (remove.checked && j.origin !== 'fk') removed.add(j);
      else removed.delete(j);
    });
    const show = () => {
      from.className = `badge ${j.origin !== 'fk' && !j.confirmed ? 'warn' : ''}`;
      if (!removed.has(j)) return;
      const list = row.parentNode;
      row.remove();
      if (list && !list.children.length) list.replaceWith(noJoins());
    };
    show();
    shows.push(show);
    return row;
  });
  const [descriptionRow, description] = field('About this database', { tag: 'textarea', rows: 5, value: doc.description });
  edits.push(() => { doc.description = description.value; });
  const terms = el('div', {});
  const addTerm = term => {
    const [termRow, name] = field('Term', { value: term.term });
    const [meaningRow, meaning] = field('Meaning', { value: term.meaning });
    let removed = false;
    const drop = button('Remove', 'small', null, () => {
      removed = true;
      dirty = true;
      group.remove();
      add.focus();
    });
    drop.ariaLabel = `Remove the glossary word ${term.term || 'just added'}`;
    const from = el('small', { className: 'source' });
    const say = () => { from.textContent = term.term ? sourceLabel(term.origin, term.meaning, workspace, term.file) : ''; };
    say();
    const group = el('fieldset', { className: 'term' }, termRow, meaningRow, drop, from);
    terms.append(group);
    shows.push(() => { say(); if (!term.term) group.remove(); });
    edits.push(() => {
      if (removed) {
        const at = doc.glossary.indexOf(term);
        if (at >= 0) doc.glossary.splice(at, 1);
        return;
      }
      if (name.value !== term.term || meaning.value !== term.meaning) term.origin = 'user';
      term.term = name.value.trim();
      term.meaning = meaning.value;
      const at = doc.glossary.indexOf(term);
      if (!term.term && at >= 0) doc.glossary.splice(at, 1);
      else if (term.term && at < 0) doc.glossary.push(term);
    });
  };
  // A copy: an edit takes a removed word out of the list while the list is walked.
  [...doc.glossary].forEach(addTerm);
  const add = button('Add a term', 'ghost', 'plus', () => addTerm({ term: '', meaning: '', origin: 'user' }));

  const node = form('Save changes', async () => {
    edits.forEach(apply => apply());
    // The ticked joins are left out of what is sent; the list itself changes only when that was saved.
    const kept = doc.joins.filter(j => !removed.has(j));
    try {
      current = (await api('PUT', `/workspaces/${id}/knowledge`, { version: current, doc: { ...doc, joins: kept } })).version;
    } catch (error) {
      // The screen keeps every edit; only the person can say what to do with them.
      throw error.code === 'STALE' ? new Error(changedOnScreen) : error;
    }
    doc.joins = doc.joins.filter(j => kept.includes(j));
    dirty = false;
    shows.forEach(show => show());
    return 'Saved. The next question uses it.';
  }, card(null, descriptionRow),
  el('div', { className: 'section-head' }, el('h2', {}, `Tables (${doc.tables.length})`), find), el('div', { className: 'chips' }, bareOnly), ...tables,
  card('Joins', ...(joins.length ? [el('p', { className: 'muted' }, wrongJoinNote), el('ul', { className: 'joins' }, ...joins)] : [noJoins()])),
  card('Glossary', el('p', { className: 'muted' }, 'Words your team uses, and what they mean in this data.'), terms, add));
  node.classList.add('sticky-save');
  // The search box changes nothing that is saved.
  for (const type of ['input', 'change']) node.addEventListener(type, event => { if (event.target !== find) dirty = true; });
  countBare();
  editState.unsaved = () => dirty;
  if (map) view.append(map.node);
  view.append(node);
}

