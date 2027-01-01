// Where the stored schema came from; empty when there is none.
function schemaLine(workspace) {
  if (!workspace.schemaSource) return '';
  const day = workspace.schemaReadAt ? `, ${dayOf(workspace.schemaReadAt)}` : '';
  const from = workspace.schemaSource === 'file' ? `Schema from the file ${workspace.schemaFile ?? 'you gave'}${day}.`
    : `${'Schema read from the database'}${day}.`;
  return workspace.hasConnection ? from : `${from} No database is connected, so SQL is not run.`;
}

// What a schema read changed, as short lists.
function changes(differences) {
  if (!differences) return null;
  return el('div', {}, el('p', {}, 'The database differs from the schema stored before:'),
    ...[listed('Tables no longer there', differences.tablesGone), listed('New tables', differences.tablesNew),
      listed('Columns no longer there', differences.columnsGone), listed('New columns', differences.columnsNew),
      listed('Types changed', differences.typesChanged?.map(t => `${t.column}: ${t.was} to ${t.now}`)),
      listed('Joins no longer there', differences.joinsGone?.map(j => `${j.from} to ${j.to}`))].filter(Boolean));
}

// What the person can do about a refused schema file.
const fileAdvice = {
  BAD_FILE: 'Export the schema only (tables, keys and comments) as SQL, check the database type, then try again.',
  TOO_LARGE: 'Export the schema without its data, then try again.',
  HAS_CONNECTION: 'Reload this page. To use a file instead, remove the connection first.',
  DEMO_LIMIT: 'Use a file with fewer tables, or connect the sample database instead.',
};

// What to do after a schema was read. Files help and are not needed; the first time, asking is offered at once.
function nextSteps(id, first) {
  return el('div', { className: 'actions' }, ...[
    first && button('Start asking', 'primary', null, () => { location.hash = `#/w/${id}/ask`; }),
    el('a', { href: `#/w/${id}/upload` }, 'Next: add files that explain the data (optional)'),
  ].filter(Boolean));
}

// The form for a schema file; `done` redraws what depends on the stored schema and answers the workspace as it is now.
function schemaFile(id, workspace, ai, done) {
  let stored = !!workspace.schemaSource;
  const way = (label, hint, checked) => {
    const input = el('input', { type: 'radio', name: 'schema-mode', checked });
    return [el('label', { className: 'check' }, input, el('span', {}, label, el('small', {}, hint))), input];
  };
  const [addRow, add] = way('Add tables from another file', 'Tables in the file are added or updated. All other tables stay.', true);
  const [replaceRow] = way('Replace with another file', 'Tables that are not in the new file are removed, with their descriptions.', false);
  const modes = el('fieldset', { className: 'modes' }, el('legend', {}, 'What should this file do?'), addRow, replaceRow,
    el('p', { className: 'muted' }, 'What you wrote is kept for tables and columns with the same name.'),
    el('p', { className: 'muted' }, 'A description of a column that is not in the new file is removed.'));
  const [kindRow, dialect] = select('Database the SQL is for',
    [['', 'Choose one'], ['postgres', 'PostgreSQL'], ['sqlserver', 'SQL Server']], workspace.dialect ?? '');
  dialect.required = true;
  const [file, drop] = dropArea({ accept: '.sql' }, 'Drop one SQL file here or click to choose', `SQL table definitions (CREATE TABLE) with keys and comments, up to ${hosted ? '128 KB' : '2 MB'}. Nothing in it is run.`);
  // The measured numbers are of a model that answers on this computer.
  const measured = !away(ai) && !cloudOf(ai).on && el('p', { className: 'muted' });
  const say = () => {
    if (measured) {
      measured.textContent = dialect.value === 'sqlserver' ? 'SQL Server questions are not measured.'
        : 'In our test with a PostgreSQL sample and no connection, each built-in model got about 10 of 34 simple questions right and none of 36 complex ones.';
    }
  };
  dialect.addEventListener('change', say);
  say();
  const upload = form('Use this schema', async () => {
    const first = !stored;
    const adding = stored && add.checked;
    if (stored && !adding && !confirm('Replace all tables? Tables that are not in this file are removed, with their descriptions.')) return '';
    const mode = adding ? '&mode=add' : '';
    const data = new FormData();
    data.append('file', file.files[0]);
    let report;
    try {
      report = await api('PUT', `/workspaces/${id}/schema?dialect=${dialect.value}${mode}`, data);
    } catch (error) {
      const advice = fileAdvice[error.code];
      if (!advice) throw error;
      return el('div', {}, formError(error), el('p', {}, advice));
    }
    stored = !!(await done()).schemaSource;
    arrange();
    return callout('good', `${report.tables} tables, ${report.columns} columns and ${report.joins} joins read.`,
      ...[adding ? el('p', {}, `${report.added} tables added, ${report.updated} updated, ${report.kept} kept.`)
        : (report.added > 0 || report.removed > 0) && el('p', {}, `${report.added} tables added, ${report.removed} removed.`),
        report.lostDescriptions > 0 && el('p', {}, report.lostDescriptions === 1
          ? '1 description was on a column that is not in this file any more.'
          : `${report.lostDescriptions} descriptions were on columns that are not in this file any more.`),
        listed('Tables left out', report.leftOut), listed('Statements not understood', report.skipped),
        listed('Keys or comments for something the file does not give', report.unknown),
        report.ignored > 0 && el('p', {}, `Other statements, such as data, rights and settings, ignored: ${report.ignored}.`),
        nextSteps(id, first)].filter(Boolean));
  }, el('div', { className: 'file-parts' }, el('div', {}, modes, kindRow), el('div', {}, drop)));
  // With no stored schema there is nothing to add to or to replace.
  const action = upload.querySelector('button.primary');
  const arrange = () => {
    modes.hidden = !stored;
    action.textContent = !stored ? 'Use this schema' : add.checked ? 'Add tables' : 'Replace all tables';
  };
  modes.addEventListener('change', arrange);
  arrange();
  return card('Add tables from a file',
    el('p', {}, 'No database is connected, so the app cannot run the SQL or check it against your data. You get a draft to check and run yourself.'),
    measured,
    upload);
}

// The saved connection in plain words, with its actions. `read` is the form that reads the tables again; it is kept by
// the screen, so what it said stays when the card is drawn anew.
function connectionCard(saved, workspace, read, change, remove) {
  const ready = saved.schemaRead;
  const day = !ready ? 'tables not read yet'
    : workspace.schemaReadAt ? `tables read on ${dayOf(workspace.schemaReadAt)}` : 'tables read';
  const kind = saved.kind === 'sqlserver' ? 'SQL Server' : 'PostgreSQL';
  return el('section', { className: `card status-card ${ready ? 'good' : 'warn'}` },
    el('div', { className: 'status-head' }, el('span', { className: 'state-mark' }, icon(ready ? 'check' : 'alert')),
      el('div', {}, el('h2', {}, `Connected to ${saved.database} on ${saved.host}`), el('p', { className: 'muted' }, day))),
    el('dl', { className: 'facts' }, el('dt', {}, 'Database type'), el('dd', {}, kind), el('dt', {}, 'Port'), el('dd', {}, String(saved.port)),
      el('dt', {}, 'Read-only user'), el('dd', {}, saved.username),
      el('dt', {}, 'Encrypted (TLS)'), el('dd', {}, !saved.useTls ? 'No' : saved.trustCert ? 'Yes, certificate not checked' : 'Yes')),
    read,
    el('div', { className: 'actions' }, ...[change, remove].filter(Boolean)),
    ...[workspace.canDelete === false && el('p', { className: 'muted' }, keptForDemo)].filter(Boolean));
}

// The popup that adds or changes the connection. The password is typed into a fresh field each time and is never shown.
function connectionPopup(id, saved, workspace, opener) {
  const warn = fromFile(workspace) ? callout('warn',
    'Saving a connection replaces the schema from the file with a live read of the database. What you wrote is kept by name, and the differences are listed.') : '';
  const [kindRow, kind] = select('Database type', [['postgres', 'PostgreSQL'], ['sqlserver', 'SQL Server']], saved?.kind ?? 'postgres');
  const [hostRow, host] = field('Host', { required: true, value: saved?.host ?? '127.0.0.1' });
  const [portRow, port] = field('Port', { type: 'number', required: true, min: 1, max: 65535, value: saved?.port ?? 5432 });
  const [dbRow, database] = field('Database', { required: true, value: saved?.database ?? '' });
  const [userRow, username] = field('Read-only user', { required: true, value: saved?.username ?? '', autocomplete: 'off' });
  const [passwordRow, password] = field(saved ? 'Password (enter again to change anything)' : 'Password', { type: 'password', required: true, autocomplete: 'new-password' });
  const [tlsRow, useTls] = check('Use TLS', saved?.useTls ?? true);
  const [trustRow, trustCert] = check('Trust the server certificate without checking it', saved?.trustCert ?? false);
  kind.addEventListener('change', () => { port.value = kind.value === 'postgres' ? 5432 : 1433; });
  const about = el('p', { className: 'muted' }, 'Use a database account that can only read.',
    info(['An account that can change data is refused.',
      hosted ? null : 'Before you connect a real database, read the section of that name in README.md.'].filter(Boolean)));
  const typed = () => [kind.value, host.value, port.value, database.value, username.value, password.value, useTls.checked, trustCert.checked].join('\n');
  const before = typed();
  return editPopup({
    title: saved ? 'Change the connection' : 'Connect a database',
    body: [warn, about, el('div', { className: 'grid' }, kindRow, hostRow, portRow, dbRow, userRow, passwordRow), tlsRow, trustRow],
    saveLabel: 'Test and save',
    changed: () => typed() !== before,
    opener,
    save: () => api('PUT', `/workspaces/${id}/connection`, {
      kind: kind.value, host: host.value, port: Number(port.value), database: database.value,
      username: username.value, password: password.value, useTls: useTls.checked, trustCert: trustCert.checked,
    }),
  });
}

// The names of the tables the app knows, with the next step.
function knownTables(id, tables) {
  const shown = 60;
  const names = tables.slice(0, shown).map(t => el('li', { className: t.excluded ? 'left-out' : '', title: t.meaning || '' }, t.name));
  return el('section', { className: 'card known' },
    el('h2', {}, `Tables the app knows (${tables.length})`),
    el('ul', { className: 'table-names' }, ...names),
    ...[tables.length > shown && el('p', { className: 'muted' }, `and ${tables.length - shown} more.`)].filter(Boolean),
    el('p', {}, el('a', { href: `#/w/${id}/review` }, 'Next: check your tables')));
}

// The files that explain the data: the upload, and what was read from each file.
function filesCards(id, ai, workspace, uploaded) {
  const files = el('ul', { className: 'files' });
  const count = n => `${n} ${n === 1 ? 'description' : 'descriptions'}`;
  const added = r => [r.added > 0 && `Added ${count(r.added)}.`, r.updated > 0 && `Updated ${count(r.updated)}.`].filter(Boolean).join(' ')
    || 'Nothing new in this file.';
  const describe = r => added(r) +
    (r.unknown.length ? ` Not in the database: ${r.unknown.join(', ')}.` : '') +
    (r.skipped.length ? ` Skipped: ${r.skipped.join('; ')}.` : '') + (r.note ? ` ${r.note}` : '');
  const refresh = async () => {
    const list = await api('GET', `/workspaces/${id}/sources`);
    files.replaceChildren(...(list.length
      ? list.map(f => el('li', {}, icon('check'), el('div', {}, el('strong', {}, f.fileName), el('span', { className: 'muted' }, describe(f.report)))))
      : [el('li', { className: 'muted' }, 'No files yet.')]));
  };
  const types = hosted ? 'CSV or JSON dictionary, MD, TXT, DOCX, Mermaid, DBML or SQL table definitions (CREATE TABLE).'
    : 'CSV or JSON dictionary, MD, TXT, DOCX, Mermaid, DBML, SQL table definitions (CREATE TABLE), ER picture or PDF.';
  const [file, drop] = dropArea({ accept: '.csv,.json,.md,.txt,.docx,.mmd,.mermaid,.dbml,.sql,.png,.jpg,.jpeg,.pdf' }, 'Drop a file here or click to choose',
    hosted ? 'SQL files up to 128 KB, others up to 512 KB.' : 'SQL files up to 2 MB, others up to 10 MB.');
  // A demo stores no file that it does not read.
  if (hosted) file.accept = '.csv,.json,.md,.txt,.docx,.mmd,.mermaid,.dbml,.sql';
  const where = whereOf(ai, workspace.settings);
  const { to } = where.cloud;
  const read = !where.here && away(ai)
    ? `What you upload is kept ${hosted ? 'on this server' : 'by this app'}. For a new question the AI model, when it is available, reads what your uploads say about the tables, together with the question. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`
    : !where.here
    ? here('What you upload is read by the AI on this computer, together with your questions. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.')
    : where.values
      ? `With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description, glossary and value lists. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`
      : `With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description and glossary. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`;
  const add = el('section', { className: 'card' },
    el('h2', {}, 'Add a file that explains your data', info(['Add a data dictionary, ER diagram or description so answers use your words.', types])),
    el('p', { className: 'muted' }, read),
    form('Upload', async () => {
      const data = new FormData();
      data.append('file', file.files[0]);
      const report = await api('POST', `/workspaces/${id}/sources`, data);
      await refresh();
      await uploaded?.();
      return callout('good', describe(report), el('p', {}, el('a', { href: `#/w/${id}/review` }, 'See them in Your tables')));
    }, drop));
  const list = card('Files you added', files);
  return { add, list, refresh };
}

// One page for where the tables come from: the connection or the schema file, the files, and what the app knows.
// Database and Files are the same page; `title` says which address was opened.
async function sourcesPage(view, id, saved, workspace, ai, title) {
  view.classList.add('rest');
  const board = el('div', { className: 'board' });
  const from = el('p', { className: 'muted from' });
  const status = el('div', { role: 'status' });
  // null until it is asked for, then the list of tables.
  let tables = [];
  const known = async () => {
    tables = hasSchema(workspace) ? await api('GET', `/workspaces/${id}/knowledge`).then(k => k?.doc?.tables ?? [], () => []) : [];
  };
  const files = filesCards(id, ai, workspace, async () => { await known(); draw(); });
  const refresh = async () => {
    workspace = await api('GET', `/workspaces/${id}`);
    await known();
    draw();
    return workspace;
  };
  const read = form('Read the tables again', async () => {
    const first = !workspace.schemaReadAt;
    const summary = await api('POST', `/workspaces/${id}/introspect`);
    saved = { ...saved, schemaRead: true };
    await refresh();
    return callout('good', `Read-only confirmed. ${summary.tables} tables and ${summary.joins} joins read.`,
      ...[changes(summary.differences), nextSteps(id, first)].filter(Boolean));
  });
  read.querySelector('button').className = '';
  const open = async opener => {
    if (!await connectionPopup(id, saved, workspace, opener)) return;
    status.replaceChildren();
    // The schema of a file went with the save.
    workspace = await api('GET', `/workspaces/${id}`);
    saved = await connectionOf(id, workspace);
    await known();
    draw();
    // Reads the tables with the connection just saved; the card says how it went.
    read.requestSubmit();
  };
  const removeConnection = async remove => {
    const question = [
      'Remove the connection of this workspace?',
      'Erased: the saved host, user and password.',
      'Kept: the schema as last read, your descriptions, files, chats and saved questions. New questions get SQL that is not run.',
      'Nothing in your database is touched.',
    ].join('\n\n');
    if (!confirm(question)) return;
    remove.disabled = true;
    try {
      await api('DELETE', `/workspaces/${id}/connection`);
      await route();
      main.focus();
    } catch (error) {
      status.replaceChildren(formError(error));
      remove.disabled = false;
    }
  };
  // The card of the schema file, made once: what it said after an upload stays.
  let fileCard = null, fileOpen = fromFile(workspace);
  const draw = () => {
    // A demo takes a schema file from its owner alone, and its screen removes no connection.
    const offerFile = takesSchemaFile() && !saved;
    const offerRemove = !hosted && workspace.canDelete !== false;
    from.textContent = saved ? '' : schemaLine(workspace);
    from.hidden = !from.textContent;
    const cards = [];
    if (saved) {
      const change = button('Change', '', 'edit', () => open(change));
      const remove = offerRemove && button('Remove the connection', 'ghost small', 'trash', () => removeConnection(remove));
      cards.push(connectionCard(saved, workspace, read, change, remove));
    } else {
      const choice = (glyph, label, line, press) => {
        const node = el('button', { type: 'button', className: 'choice' }, el('span', { className: 'state-mark' }, icon(glyph)),
          el('span', {}, el('strong', {}, label), el('small', {}, line)));
        node.addEventListener('click', () => press(node));
        return node;
      };
      const choices = el('div', { className: 'choices', role: 'group', ariaLabel: 'How to give the tables' }, ...[
        choice('plug', 'Connect a database', 'The app reads the tables and runs the SQL.', open),
        offerFile && choice('upload', 'Add tables from a file', 'No connection: you get SQL as a draft, not run.', () => {
          fileOpen = true;
          draw();
          fileCard.scrollIntoView({ block: 'nearest' });
          fileCard.querySelector('input:checked, select, input')?.focus();
        }),
      ].filter(Boolean));
      cards.push(choices);
      if (offerFile) {
        fileCard ??= schemaFile(id, workspace, ai, refresh);
        fileCard.classList.add('file-card');
        fileCard.hidden = !fileOpen;
        cards.push(fileCard);
      }
    }
    cards.push(files.add, files.list);
    if (tables.length) cards.push(knownTables(id, tables));
    board.classList.toggle('unlinked', !saved);
    board.replaceChildren(...cards);
  };
  await known();
  draw();
  const headTitle = title === 'Files' ? titleRow('Files', workspace) : titleRow('Database', workspace);
  view.append(head(headTitle), from, status, board);
  await files.refresh();
  // The Files address shows the same page at its part.
  if (title === 'Files') files.add.scrollIntoView({ block: 'nearest' });
}

async function connect(view, id) {
  const own = api('GET', `/workspaces/${id}`);
  const [saved, workspace, ai] = await Promise.all([connectionOf(id, own), own, api('GET', '/ai')]);
  await sourcesPage(view, id, saved, workspace, ai, 'Database');
}

async function upload(view, id) {
  const own = api('GET', `/workspaces/${id}`);
  const [saved, workspace, ai] = await Promise.all([connectionOf(id, own), own, api('GET', '/ai')]);
  await sourcesPage(view, id, saved, workspace, ai, 'Files');
}
