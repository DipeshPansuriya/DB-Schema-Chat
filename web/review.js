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
  const kind = origin === 'fk' ? 'Set in the database' : origin === 'diagram' || origin === 'inferred' ? 'Guess from a diagram' : null;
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

// The short word for a source, for the narrow column of the list and of the columns; sourceLabel says it in full.
function tableSource(origin, meaning, workspace, file) {
  if (!meaning) return 'Nothing yet';
  if (origin === 'user') return 'You typed it';
  if (file) return file;
  if (!origin) return workspace.schemaSource === 'file' ? 'Schema file comment' : 'Database comment';
  return 'Uploaded file';
}

// The same under an opened description.
function tableSourceLine(origin, meaning, workspace, file) {
  if (!meaning) return 'Nothing is written yet';
  const from = origin === 'user' ? 'you typed it' : file ? `the file ${file}`
    : origin ? 'a file you uploaded' : workspace.schemaSource === 'file' ? 'a comment in the schema file' : 'a comment in your database';
  return `Where this text came from: ${from}`;
}

const leftOutNote = () => el('p', { className: 'muted' }, '"Do not use" keeps a table or column out of questions in this workspace. It does not cover database views that read it, and it does not change what the database account can read. To protect data, do not grant it to that account.');

async function review(view, id) {
  const own = api('GET', `/workspaces/${id}`);
  const [{ version, doc }, saved, workspace] = await Promise.all(
    [api('GET', `/workspaces/${id}/knowledge`), connectionOf(id, own), own]);
  let current = version;
  let dirty = false;
  view.append(head(titleRow('Your tables', workspace), 'Read each short description. Change what is wrong, then press Save. Then ask your question.'));
  view.append(notRead(saved) || '');
  const news = saved && workspace.hasConnection && readDatabaseAgain(id);
  const addFile = fromFile(workspace) && takesSchemaFile() && el('p', {}, el('a', { href: `#/w/${id}/connect` }, 'Add tables from a file'));
  if (!doc.tables.length) {
    view.append(news || '', addFile || '', el('p', { className: 'empty' }, 'No tables yet. ',
      !saved && el('a', { href: `#/w/${id}/connect` }, takesSchemaFile() ? 'Add your database or a schema file first.' : 'Add your database first.')));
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
    const [row, input] = field(label, { value: target[key], placeholder: 'Say it in a few words' });
    const from = source(() => tableSourceLine(target.origin, target[key], workspace, target.file));
    const full = () => { from.title = sourceLabel(target.origin, target[key], workspace, target.file); };
    full();
    shows.push(full);
    if (key === 'meaning') row.append(from);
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
    const mark = badge('Left out', 'warn');
    const show = () => { mark.hidden = !target.excluded; };
    show();
    shows.push(show);
    return mark;
  };
  const column = c => {
    const meaning = el('input', { value: c.meaning, placeholder: 'Not written yet', ariaLabel: `Meaning of ${c.name}` });
    edits.push(() => {
      if (meaning.value !== c.meaning) { c.meaning = meaning.value; c.origin = 'user'; }
    });
    const from = source(() => tableSource(c.origin, c.meaning, workspace, c.file));
    const full = () => { from.title = sourceLabel(c.origin, c.meaning, workspace, c.file); };
    full();
    shows.push(full);
    return el('tr', {},
      el('td', {}, el('code', {}, c.name), c.pk && badge('key', 'accent'), excludedMark(c)),
      el('td', {}, c.type), el('td', {}, meaning), el('td', {}, from),
      el('td', { className: 'xcol' }, exclude(c, 'Do not use')));
  };
  const severalSchemas = new Set(doc.tables.map(t => t.schema)).size > 1;
  const nameOf = t => (severalSchemas ? `${t.schema}.${t.name}` : t.name);

  // ---- the columns of one table: built when first asked for, then kept with what was typed ----
  const built = new Map();
  const columnsOf = t => {
    if (!built.has(t)) {
      built.set(t, el('table', {},
        el('thead', {}, el('tr', {}, ...['Column', 'Type', 'What it is', 'Text came from'].map(name => el('th', { scope: 'col' }, name)),
          el('th', { scope: 'col', className: 'xcol' }, 'Do not use'))),
        el('tbody', {}, ...t.columns.map(column))));
    }
    return built.get(t);
  };
  const colTitle = el('h2', { id: 'col-title' });
  const leaveOut = button('Leave columns out', 'ghost small', null, () => {
    const on = !colPanel.classList.contains('leaving');
    colPanel.classList.toggle('leaving', on);
    leaveOut.setAttribute('aria-pressed', String(on));
  });
  leaveOut.setAttribute('aria-pressed', 'false');
  const colScroll = el('div', { className: 'scroll', tabIndex: 0, role: 'region', ariaLabel: 'Columns' });
  const colPanel = el('section', { className: 'colpanel' }, el('div', { className: 'colhead' }, colTitle, leaveOut), colScroll);

  // ---- the list ----
  const phone = matchMedia('(max-width: 40rem)');
  let map = null;
  let picked = null;
  const rows = [];
  // The columns stand under the list; on a phone they are inside the opened row.
  const place = () => {
    if (!picked) return;
    const row = rows[doc.tables.indexOf(picked)];
    colTitle.textContent = `Columns of ${nameOf(picked)}`;
    const table = columnsOf(picked);
    if (phone.matches) row.holder.replaceChildren(table);
    else colScroll.replaceChildren(table);
  };
  const pick = t => {
    picked = t;
    rows.forEach((row, i) => row.node.toggleAttribute('data-picked', doc.tables[i] === t));
    place();
  };
  phone.addEventListener('change', () => {
    rows.forEach((row, i) => { if (row.details.open) row.holder.replaceChildren(columnsOf(doc.tables[i])); });
    place();
  });
  const row = t => {
    const text = el('span', {});
    const show = () => { text.textContent = t.meaning || 'No description yet'; };
    const need = el('span', { className: 'need' }, badge('Needs a description', 'warn'));
    const from = el('span', { className: 'src muted small' });
    const state = () => {
      show();
      need.hidden = !!t.meaning;
      from.hidden = !t.meaning;
      from.textContent = tableSource(t.origin, t.meaning, workspace, t.file);
      from.title = sourceLabel(t.origin, t.meaning, workspace, t.file);
    };
    state();
    shows.push(state);
    const summary = el('summary', {},
      el('code', { title: `${t.schema}.${t.name}` }, nameOf(t)),
      el('span', { className: 'desc' }, text, excludedMark(t)),
      need, from,
      el('span', { className: 'cols muted small' }, String(t.columns.length), el('span', { className: 'sr' }, ' columns')),
      el('span', { className: 'edit' }, 'Open to change'));
    const holder = el('div', { className: 'holder' });
    const details = el('details', {}, summary,
      el('div', { className: 'inner' },
        bind(`What is in ${nameOf(t)}?`, t, 'meaning'), bind('What is it used for?', t, 'usage'),
        holder,
        exclude(t, 'Do not use this table in questions'), leftOutNote(),
        button('Show on map', 'ghost small', null, () => map.show(t))));
    summary.addEventListener('click', () => {
      pick(t);
      map.pick(t);
      if (phone.matches) holder.replaceChildren(columnsOf(t));
    });
    return { node: el('li', {}, details), details, summary, holder };
  };

  // The table map (tablemap.js): a node pressed there picks the same table here.
  map = tableMap(doc, workspace, table => openTable(table), ({ schema, name }) => {
    const t = doc.tables.find(x => x.schema === schema && x.name === name);
    if (t && t !== picked) pick(t);
  });
  shows.push(() => map.redraw());
  rows.push(...doc.tables.map(row));

  const find = el('input', { type: 'search', placeholder: 'Find a table', ariaLabel: 'Find a table' });
  const nothing = el('p', { className: 'muted', role: 'status', hidden: true });
  let onlyBare = false;
  const filter = () => {
    const wanted = find.value.trim().toLowerCase();
    doc.tables.forEach((t, i) => {
      rows[i].node.hidden = (onlyBare && !!t.meaning) || !`${t.schema}.${t.name} ${t.meaning}`.toLowerCase().includes(wanted);
    });
    nothing.textContent = 'No table matches.';
    nothing.hidden = rows.some(r => !r.node.hidden);
  };
  find.addEventListener('input', filter);
  // Enter shows the named table, on the map too, and saves nothing.
  find.addEventListener('keydown', event => {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    if (!find.value.trim()) return;
    const found = map.find(find.value);
    const t = found && doc.tables.find(x => x.schema === found.schema && x.name === found.name);
    if (!t) {
      nothing.textContent = 'No table with that name.';
      nothing.hidden = false;
      return;
    }
    pick(t);
    map.pick(t);
    rows[doc.tables.indexOf(t)].node.scrollIntoView({ block: 'nearest' });
  });
  // The count in the save bar is the filter: no row of its own beside the search.
  const bareOnly = button('', 'bare-only', null, () => {
    onlyBare = !onlyBare;
    countBare();
  });
  bareOnly.setAttribute('aria-pressed', 'false');
  // From the map: the table's row in the list, shown again if the search or the filter hid it.
  const openTable = ({ schema, name }) => {
    const at = doc.tables.findIndex(t => t.schema === schema && t.name === name);
    if (at < 0) return;
    if (rows[at].node.hidden) {
      find.value = '';
      onlyBare = false;
      countBare();
    }
    rows[at].details.open = true;
    pick(doc.tables[at]);
    if (phone.matches) rows[at].holder.replaceChildren(columnsOf(doc.tables[at]));
    rows[at].summary.focus();
  };
  const left = el('strong', {}, 'Every table has a description.');
  const countBare = () => {
    const bare = doc.tables.filter(t => !t.meaning).length;
    bareOnly.title = `Show tables without a description (${bare})`;
    if (!bare) {
      onlyBare = false;
    }
    bareOnly.setAttribute('aria-pressed', String(onlyBare));
    bareOnly.textContent = onlyBare ? `Showing ${bare} without a description. Show all.`
      : bare === 1 ? '1 table needs a description.' : `${bare} tables need a description.`;
    bareOnly.hidden = !bare;
    left.hidden = !!bare;
    filter();
  };
  shows.push(countBare);

  // ---- the folds under the list ----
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
    const [termRow, name] = field('Word', { value: term.term });
    const [meaningRow, meaning] = field('Meaning', { value: term.meaning });
    let removed = false;
    const drop = button('Remove', 'small', null, () => {
      removed = true;
      dirty = true;
      group.remove();
      add.focus();
    });
    drop.ariaLabel = `Remove the word ${term.term || 'just added'}`;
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
  const add = button('Add a word', 'ghost', 'plus', () => addTerm({ term: '', meaning: '', origin: 'user' }));
  const fold = (title, ...children) => el('details', { className: 'card fold' }, el('summary', {}, title), ...children);
  const joinsFold = fold('', ...(joins.length ? [el('p', { className: 'muted' }, wrongJoinNote), el('ul', { className: 'joins' }, ...joins)] : [noJoins()]));
  const wordsFold = fold('', el('p', { className: 'muted' }, 'Words your team uses, and what they mean in this data.'), terms, add);
  const counts = () => {
    joinsFold.firstElementChild.textContent = `How tables connect (${doc.joins.length})`;
    wordsFold.firstElementChild.textContent = `Your team's words (${doc.glossary.length})`;
  };
  shows.push(counts);

  // A phone shows one closed fold for the three, so that the first view is the search, the list and the save bar.
  const folds = [joinsFold, wordsFold, fold('About this database', descriptionRow, news, addFile)];
  const more = el('details', { className: 'morefolds' }, el('summary', {}, 'Connections, words and about this database'), ...folds);
  more.open = !phone.matches;
  phone.addEventListener('change', () => { more.open = !phone.matches; });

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
  }, el('div', { className: 'tsplit' },
    el('div', { className: 'tleft' },
      el('div', { className: 'tfind' }, el('label', { className: 'field' }, find)),
      nothing,
      el('div', { className: 'thead', ariaHidden: 'true' }, ...['Table', 'What is in it', 'Text came from', 'Columns'].map(name => el('span', {}, name))),
      el('ul', { className: 'tlist', ariaLabel: `Tables (${doc.tables.length})` }, ...rows.map(r => r.node)),
      colPanel, more),
    map.node));
  node.classList.add('yt');
  const actions = node.lastElementChild;
  const status = actions.lastElementChild;
  actions.prepend(el('p', {}, bareOnly, left, ' ', el('span', { className: 'muted small' }, 'Saving is safe. Your database is not changed.')));
  actions.insertBefore(el('a', { className: 'golink', href: `#/w/${id}/ask` }, 'Go to Chat'), status);
  // The search box and the map change nothing that is saved.
  for (const type of ['input', 'change']) {
    node.addEventListener(type, event => { if (event.target !== find && !map.node.contains(event.target)) dirty = true; });
  }
  counts();
  countBare();
  const start = map.current();
  pick(doc.tables.find(t => t.schema === start.schema && t.name === start.name) ?? doc.tables[0]);
  editState.unsaved = () => dirty;
  view.append(node);
}
