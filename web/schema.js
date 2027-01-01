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
  }, el('div', { className: 'cols' }, el('div', {}, modes, kindRow), el('div', {}, drop)));
  // With no stored schema there is nothing to add to or to replace.
  const action = upload.querySelector('button.primary');
  const arrange = () => {
    modes.hidden = !stored;
    action.textContent = !stored ? 'Use this schema' : add.checked ? 'Add tables' : 'Replace all tables';
  };
  modes.addEventListener('change', arrange);
  arrange();
  return card(null,
    el('p', {}, 'No database is connected, so the app cannot run the SQL or check it against your data. You get a draft to check and run yourself.'),
    measured,
    upload);
}

async function connect(view, id) {
  const own = api('GET', `/workspaces/${id}`);
  let [saved, workspace, ai] = await Promise.all([connectionOf(id, own), own, api('GET', '/ai')]);
  // A demo takes a schema file from its owner alone, and its screen removes no connection.
  const offerFile = takesSchemaFile() && !saved;
  const offerRemove = !hosted && workspace.canDelete !== false;
  const from = el('p', { className: 'muted' });
  const warn = el('div', {});
  const draw = () => {
    from.textContent = schemaLine(workspace);
    from.hidden = !from.textContent;
    warn.replaceChildren(fromFile(workspace) ? callout('warn',
      'Saving a connection replaces the schema from the file with a live read of the database. What you wrote is kept by name, and the differences are listed.') : '');
  };
  const refresh = async () => {
    workspace = await api('GET', `/workspaces/${id}`);
    draw();
    return workspace;
  };
  draw();
  const unread = saved && !saved.schemaRead && badge('Schema not read', 'warn');
  const readSchema = async () => {
    const first = !workspace.schemaReadAt;
    const summary = await api('POST', `/workspaces/${id}/introspect`);
    if (unread) unread.remove();
    await refresh();
    return callout('good', `Read-only confirmed. ${summary.tables} tables and ${summary.joins} joins read.`,
      ...[changes(summary.differences), nextSteps(id, first)].filter(Boolean));
  };
  const status = el('div', { role: 'status' });
  const remove = offerRemove && button('Remove the connection', 'small', null, async () => {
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
  });
  // One filled button a screen: saving is the first step, reading again is the quiet one.
  // What comes after, beside the form; a read says it again in its own words.
  const later = nextSteps(id, false);
  const read = form('Read the schema again', async () => {
    const said = await readSchema();
    later.hidden = true;
    return said;
  });
  read.querySelector('button').className = '';
  const again = card(null, ...[el('p', { className: 'muted' }, 'Reads the tables again with the saved connection. The password is not asked.'),
    read, remove && el('div', { className: 'actions' }, remove),
    workspace.canDelete === false && el('p', { className: 'muted' }, keptForDemo), status, later].filter(Boolean));
  again.hidden = !saved;
  const [kindRow, kind] = select('Database type', [['postgres', 'PostgreSQL'], ['sqlserver', 'SQL Server']], saved?.kind ?? 'postgres');
  const [hostRow, host] = field('Host', { required: true, value: saved?.host ?? '127.0.0.1' });
  const [portRow, port] = field('Port', { type: 'number', required: true, min: 1, max: 65535, value: saved?.port ?? 5432 });
  const [dbRow, database] = field('Database', { required: true, value: saved?.database ?? '' });
  const [userRow, username] = field('Read-only user', { required: true, value: saved?.username ?? '', autocomplete: 'off' });
  const [passwordRow, password] = field(saved ? 'Password (enter again to change anything)' : 'Password', { type: 'password', required: true, autocomplete: 'new-password' });
  const [tlsRow, useTls] = check('Use TLS', saved?.useTls ?? true);
  const [trustRow, trustCert] = check('Trust the server certificate without checking it', saved?.trustCert ?? false);
  kind.addEventListener('change', () => { port.value = kind.value === 'postgres' ? 5432 : 1433; });
  const note = hosted ? null : el('p', { className: 'muted' }, 'Before you connect a real database, read the section of that name in README.md.');
  // Two columns once a connection is saved, the form first; before that the form takes the width.
  const live = el('div', { className: 'cols' }, el('div', {}, ...[warn,
    card(null, note, form('Test and save', async () => {
      await api('PUT', `/workspaces/${id}/connection`, {
        kind: kind.value, host: host.value, port: Number(port.value), database: database.value,
        username: username.value, password: password.value, useTls: useTls.checked, trustCert: trustCert.checked,
      });
      again.hidden = false;
      // The schema of a file went with the save.
      await refresh();
      return readSchema();
    }, el('div', { className: 'grid' }, kindRow, hostRow, portRow, dbRow, userRow, passwordRow), tlsRow, trustRow))].filter(Boolean)), again);
  // The two ways, for a workspace that has no connection.
  let ways = '', file = '';
  if (offerFile) {
    file = schemaFile(id, workspace, ai, refresh);
    const way = (label, useFile) => {
      const node = button(label, 'chip', null, () => show(useFile));
      node.dataset.file = useFile ? 'yes' : '';
      return node;
    };
    ways = el('div', { className: 'chips', role: 'group', ariaLabel: 'How to give the schema' },
      way('I can connect the database', false), way('I have no connection: use a schema file', true));
    const show = useFile => {
      file.hidden = !useFile;
      live.hidden = useFile;
      for (const node of ways.children) node.setAttribute('aria-pressed', String(!!node.dataset.file === useFile));
    };
    show(fromFile(workspace));
  }
  await setupSteps(view, id, 'connect');
  const title = titleRow('Database', workspace);
  title.append(...[saved && badge('Saved', 'good'), unread].filter(Boolean));
  view.append(
    head(title, 'Use a database account that can only read. An account that can change data is refused.'),
    from, ways, live, file);
}

async function upload(view, id) {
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
  const [file, drop] = dropArea({ accept: '.csv,.json,.md,.txt,.docx,.mmd,.mermaid,.dbml,.sql,.png,.jpg,.jpeg,.pdf' }, 'Drop a file here or click to choose',
    hosted ? 'CSV or JSON dictionary, MD, TXT, DOCX, Mermaid, DBML or SQL table definitions (CREATE TABLE). SQL files up to 128 KB, others up to 512 KB.'
      : 'CSV or JSON dictionary, MD, TXT, DOCX, Mermaid, DBML, SQL table definitions (CREATE TABLE), ER picture or PDF. SQL files up to 2 MB, others up to 10 MB.');
  // A demo stores no file that it does not read.
  if (hosted) file.accept = '.csv,.json,.md,.txt,.docx,.mmd,.mermaid,.dbml,.sql';
  const own = api('GET', `/workspaces/${id}`);
  const [saved, workspace, ai] = await Promise.all([connectionOf(id, own), own, api('GET', '/ai')]);
  const where = whereOf(ai, workspace.settings);
  const { to } = where.cloud;
  const read = !where.here && away(ai)
    ? `What you upload is kept ${hosted ? 'on this server' : 'by this app'}. For a new question the AI model, when it is available, reads what your uploads say about the tables, together with the question. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`
    : !where.here
    ? here('What you upload is read by the AI on this computer, together with your questions. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.')
    : where.values
      ? `With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description, glossary and value lists. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`
      : `With each question ${to} is sent what your uploads say about the tables it needs: names, meanings, description and glossary. From SQL files of table definitions (CREATE TABLE) only foreign keys and comments are taken; nothing in them is run.`;
  await setupSteps(view, id, 'upload');
  view.append(
    head(titleRow('Files', workspace), 'Add a data dictionary, ER diagram or description so answers use your words.'),
    notRead(saved) || '',
    el('div', { className: 'cols' }, card(null,
      el('p', { className: 'muted' }, read),
      form('Upload', async () => {
        const data = new FormData();
        data.append('file', file.files[0]);
        const report = await api('POST', `/workspaces/${id}/sources`, data);
        await refresh();
        return callout('good', describe(report), el('p', {}, el('a', { href: `#/w/${id}/review` }, 'See them in Your tables')));
      }, drop)),
    card('Uploaded', files)),
    el('p', {}, el('a', { href: `#/w/${id}/review` }, 'Next: check your tables')));
  await refresh();
}

