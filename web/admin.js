// ---- Admin ----

// A workspace deleted before names were kept has none.
const workspaceName = w => w.name ?? `Workspace ${w.id}`;

// Asks before a workspace is deleted: what goes, what stays, and the name typed out.
function deleteBox(workspace, opener, deleted) {
  const [nameRow, name] = field(`To delete it, type its name: ${workspace.name}`, { autocomplete: 'off', spellcheck: false });
  const status = el('div', { role: 'status' });
  const remove = el('button', { className: 'danger', disabled: true }, 'Delete workspace');
  const items = (...texts) => el('ul', {}, ...texts.map(text => el('li', {}, text)));
  const matches = () => name.value.trim() === workspace.name.trim();
  name.addEventListener('input', () => { remove.disabled = !matches(); });
  const box = el('dialog', {});
  const node = el('form', {},
    el('h2', { id: 'delete-title' }, `Delete the workspace ${workspace.name}?`),
    el('h3', {}, 'Deleted'),
    items('The saved connection with its password', 'The uploaded files', 'The schema knowledge and views',
      'The schema as read', 'Conversations and messages', 'Saved questions'),
    el('h3', {}, 'Kept'),
    items('The history lines', 'The name of the workspace and the date'),
    el('p', {}, 'Your database is not touched. This cannot be undone.'),
    ...[hosted && workspace.hasConnection && el('p', {}, 'This is a demo. Without the sample password you cannot connect the sample again.')].filter(Boolean),
    nameRow,
    el('div', { className: 'actions' }, remove, button('Cancel', '', null, () => box.close())),
    status);
  node.addEventListener('submit', async event => {
    event.preventDefault();
    if (!matches()) return;
    remove.disabled = true;
    status.replaceChildren(el('span', { className: 'spinner', ariaHidden: 'true' }), 'Deleting...');
    try {
      await api('DELETE', `/workspaces/${workspace.id}`);
      box.close();
      await deleted();
    } catch (error) {
      status.replaceChildren(error.code === 'BUSY'
        ? callout('warn', 'A question is still running. Wait until it has ended, then delete.') : formError(error));
      remove.disabled = !matches();
    }
  });
  box.setAttribute('aria-labelledby', 'delete-title');
  // Escape and Cancel both end here: the keyboard goes back to the button that opened the box.
  box.addEventListener('close', () => { box.remove(); opener.focus(); });
  box.append(node);
  opener.closest('.page').append(box);
  box.showModal();
}

// Said once, above the next screen drawn.
const newsState = { text: null };

// Draws the screen again, so that the picker and the lists are up to date, and says what happened. Admin stays; a
// screen of the workspace that is gone gives way to Workspaces.
async function afterDelete(name) {
  newsState.text = `The workspace ${name} was deleted.`;
  if (location.hash === '#/admin' || location.hash === '#/workspaces') return route();
  location.hash = '#/workspaces';
}

function sayNews(view) {
  if (!newsState.text) return;
  view.prepend(el('div', { role: 'status' }, callout('good', ...[newsState.text].flat().filter(Boolean))));
  newsState.text = null;
  main.focus();
}

function myWorkspaces(list) {
  const row = w => {
    const remove = button('Delete', 'small', null, () => deleteBox(w, remove, () => afterDelete(w.name)));
    remove.ariaLabel = `Delete workspace ${w.name}`;
    return el('li', {},
      el('div', { className: 'grow' }, el('strong', {}, w.name), el('small', {}, `${w.tableCount} tables`)),
      w.canDelete === false ? el('small', {}, keptForDemo) : remove);
  };
  return card('My workspaces', list.length ? el('ul', { className: 'rows' }, ...list.map(row))
    : el('p', { className: 'muted' }, 'No workspaces yet.'));
}

function deletedWorkspaces(list) {
  return card('Deleted workspaces', list.length ? el('ul', { className: 'rows' }, ...list.map(w => el('li', {},
    el('div', { className: 'grow' }, el('strong', {}, workspaceName(w)),
      el('small', {}, `${w.deletedAt ? `Deleted ${dayOf(w.deletedAt)}` : 'Date not kept'}. ${w.queries} ${w.queries === 1 ? 'query' : 'queries'}.`)),
    el('a', { href: `#/admin/deleted/${w.id}`, ariaLabel: `Show queries of ${workspaceName(w)}` }, 'Show queries'))))
    : el('p', { className: 'muted' }, 'No deleted workspaces with queries.'));
}

async function deletedQueries(view, wid) {
  const [list, entries] = await Promise.all([api('GET', '/deleted-workspaces'),
    api('GET', `/deleted-workspaces/${wid}/audit?take=100`)]);
  view.append(el('p', {}, el('a', { href: '#/admin' }, 'Back to Admin')),
    head(workspaceName(list.find(w => String(w.id) === wid) ?? { id: wid }), 'Queries of a deleted workspace, newest first.'),
    queryList(entries));
}

// The one request that changes a password, for Admin and Settings. The answer brings a new sign-in key; the old one has
// ended.
async function changePassword(current, next) {
  const made = await api('POST', '/auth/password', { current, next });
  localStorage.setItem('dbsc-key', made.key);
  return 'Password changed. Your other sign-ins have ended.';
}

// The two password boxes and their rules.
function passwordFields() {
  const [currentRow, current] = field('Current password', { type: 'password', required: true, autocomplete: 'current-password' });
  const [nextRow, next] = field('New password (10 characters or more)', { type: 'password', required: true, autocomplete: 'new-password' });
  return { rows: [currentRow, nextRow], current, next };
}

function myPassword() {
  const { rows, current, next } = passwordFields();
  const password = form('Change', async () => {
    const said = await changePassword(current.value, next.value);
    current.value = next.value = '';
    return said;
  }, ...rows);
  password.querySelector('button').className = '';
  return card('My password', password);
}

// A new password is on the screen once and kept nowhere else: the next screen drops this node.
function shownOnce(email, password) {
  return callout('good', `Password for ${email}, shown once`,
    el('p', {}, el('code', { className: 'secret' }, password), ' ', copyButton(() => password)),
    el('p', {}, 'Give it to the person. They can change it under Admin.'));
}

async function people() {
  let list = [];
  const status = el('div', { role: 'status' });
  const rows = el('tbody', {});
  const [emailRow, email] = field('Email', { type: 'email', required: true, autocomplete: 'off' });
  const [personRow, person] = select('Person', [], '');
  person.required = true;

  const row = a => {
    const turn = !a.isOwner && button(a.disabled ? 'Turn on' : 'Turn off', 'small', null, async () => {
      turn.disabled = true;
      try {
        await api('PUT', `/admin/accounts/${a.id}`, { disabled: !a.disabled });
        status.replaceChildren(callout('good', `${a.email} is turned ${a.disabled ? 'on' : 'off'}.`));
        await refresh();
        rows.querySelector(`[data-key="${a.id}"]`)?.focus();
      } catch (error) {
        status.replaceChildren(formError(error));
        turn.disabled = false;
      }
    });
    if (turn) {
      turn.dataset.key = a.id;
      turn.ariaLabel = `${a.disabled ? 'Turn on' : 'Turn off'} ${a.email}`;
    }
    return el('tr', {},
      el('td', {}, a.email, a.isOwner && ' ', a.isOwner && badge('Installer', 'accent')),
      el('td', {}, el('span', { className: 'cell-label' }, 'Since: '), dayOf(a.createdAt)),
      el('td', { className: 'num' }, el('span', { className: 'cell-label' }, 'Workspaces: '), a.workspaces),
      el('td', {}, badge(a.disabled ? 'Turned off' : 'Can sign in', a.disabled ? 'warn' : 'good')),
      el('td', {}, turn));
  };

  const give = form('Give password', async () => {
    const chosen = list.find(a => String(a.id) === person.value);
    const { password } = await api('POST', `/admin/accounts/${chosen.id}/password`);
    person.value = '';
    return shownOnce(chosen.email, password);
  }, personRow);
  give.querySelector('button').className = '';
  const reset = el('div', {}, el('h3', {}, 'Give a new password'), give);

  const refresh = async () => {
    list = await api('GET', '/admin/accounts');
    rows.replaceChildren(...list.map(row));
    const others = list.filter(a => !a.isOwner);
    const chosen = person.value;
    person.replaceChildren(el('option', { value: '' }, 'Choose a person'),
      ...others.map(a => el('option', { value: String(a.id) }, a.email)));
    person.value = others.some(a => String(a.id) === chosen) ? chosen : '';
    reset.hidden = !others.length;
  };

  const add = form('Add', async () => {
    const made = await api('POST', '/admin/accounts', { email: email.value });
    email.value = '';
    // The password is shown even when the list cannot be read again.
    await refresh().catch(error => status.replaceChildren(formError(error)));
    return shownOnce(made.email, made.password);
  }, emailRow);

  await refresh();
  const table = card('People who can sign in',
    el('div', { className: 'scroll', tabIndex: 0, role: 'region', ariaLabel: 'People who can sign in' }, el('table', { className: 'people' },
      el('thead', {}, el('tr', {}, ...['Email', 'Since', 'Workspaces', 'State', 'Action'].map(t => el('th', {}, t)))),
      rows)),
    status, el('div', { className: 'cols' }, el('div', {}, el('h3', {}, 'Add a person'), add), reset));
  table.classList.add('wide-card');
  return table;
}

async function serverSettings() {
  const { registrationOpen, dataDir } = await api('GET', '/admin/server');
  return card('Server', el('dl', { className: 'facts' },
    el('dt', {}, 'New accounts from the sign-in screen'),
    el('dd', {}, registrationOpen ? callout('warn', here('Open: anyone on this computer can make an account')) : 'Closed'),
    el('dt', {}, 'Data folder'), el('dd', {}, el('code', {}, dataDir))));
}

async function admin(view, me) {
  const [mine, deleted] = await Promise.all([api('GET', '/workspaces'), api('GET', '/deleted-workspaces')]);
  const own = el('div', {}, myPassword());
  view.classList.add('rest');
  const board = el('div', { className: 'board admin-board' }, myWorkspaces(mine), deletedWorkspaces(deleted), own);
  view.append(head('Admin', here('Workspaces and accounts on this computer.')), board);
  if (me.isOwner) view.append(...await Promise.all([people(), serverSettings()]));
  // Into the board: the short card of the server beside the others, the table of people across the width.
  if (me.isOwner) {
    const server = view.lastChild;
    const everyone = server.previousSibling;
    board.append(server, everyone);
  }
}
// ---- end of admin ----

