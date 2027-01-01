// ---- screens ----

async function login(view) {
  // A new account is offered only when the app can make one.
  const { open } = await readMode().catch(() => ({ open: false }));
  const [emailRow, email] = field('Email', { type: 'email', required: true, autocomplete: 'username' });
  const [passwordRow, password] = field('Password (10 characters or more)', { type: 'password', required: true, autocomplete: 'current-password' });
  const [registerRow, register] = check('I am new: create my account', false);
  const point = text => el('li', {}, icon('check'), text);
  view.append(el('div', { className: 'signin' },
    el('div', { className: 'pitch' }, brand(),
      el('h1', {}, 'Ask your database in plain language.'),
      el('p', { className: 'muted' }, 'Get the answer, the SQL behind it and a short explanation.'),
      el('ul', {}, point('Accepts read-only database accounts only'), point('Every query is safety-checked before it runs'),
        point('Result rows are never sent to the model'))),
    el('div', { className: 'card' }, el('h2', {}, 'Sign in'), form('Continue', async () => {
      const body = { email: email.value, password: password.value };
      if (open && register.checked) await api('POST', '/auth/register', body);
      localStorage.setItem('dbsc-key', (await api('POST', '/auth/login', body)).key);
      location.hash = '#/workspaces';
    }, emailRow, passwordRow, open ? registerRow : el('p', { className: 'muted' }, here('New accounts are closed on this computer.'))), demoNotice(), themeSwitch())));
}

// `canDelete: false`: the demo made this workspace ready for the account, and the server refuses both removals.
const keptForDemo = 'This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again.';

async function workspaces(view) {
  const list = await api('GET', '/workspaces');
  await Promise.all(list.filter(w => w.hasConnection).map(async w => { w.unread = (await connectionOf(w.id, w))?.schemaRead === false; }));
  const state = w => fromFile(w) ? badge('Schema file, not connected')
    : !w.hasConnection ? badge('Not connected')
    : w.unread ? badge('Connected, schema not read', 'warn') : badge('Connected', 'good');
  const [nameRow, name] = field('New workspace name', { required: true, maxLength: 100, placeholder: 'Shop, Finance, ...' });
  const tile = w => {
    const remove = button('Delete', 'ghost small', null, () => deleteBox(w, remove, () => afterDelete(w.name)));
    remove.ariaLabel = `Delete workspace ${w.name}`;
    return el('li', {},
      el('a', { className: 'tile', href: `#/w/${w.id}/${hasSchema(w) && !w.unread ? 'ask' : 'connect'}` },
        el('strong', {}, w.name),
        el('span', { className: 'muted' }, `${w.tableCount} tables`),
        state(w),
        el('span', {}, !hasSchema(w) ? 'Next: connect the database' : w.unread ? 'Next: read the schema' : 'Ready to ask')),
      w.canDelete === false ? el('p', { className: 'muted' }, keptForDemo) : remove);
  };
  view.append(
    head('Workspaces', 'One workspace per database.'),
    firstSteps({ list }) ?? '',
    list.length ? el('ul', { className: 'tiles' }, ...list.map(tile))
      : el('p', { className: 'empty' }, 'No workspaces yet. Create the first one below.'),
    card('New workspace', form('Create workspace', async () => {
      const created = await api('POST', '/workspaces', { name: name.value });
      const ai = await api('GET', '/ai');
      location.hash = `#/w/${created.id}/${ai.selected || cloudOf(ai).on ? 'connect' : 'ai'}`;
    }, nameRow)));
}

// A file input with its drop area.
function dropArea(props, prompt, hint) {
  const file = el('input', { type: 'file', required: true, ...props });
  const chosen = el('strong', {}, prompt);
  const drop = el('label', { className: 'drop' }, icon('upload'), chosen, el('small', {}, hint), file);
  file.addEventListener('change', () => { chosen.textContent = file.files[0]?.name ?? prompt; });
  for (const type of ['dragenter', 'dragover']) drop.addEventListener(type, () => drop.classList.add('over'));
  for (const type of ['dragleave', 'drop']) drop.addEventListener(type, () => drop.classList.remove('over'));
  return [file, drop];
}

// A list that can be opened; nothing when it is empty. The names come from a file or a database.
const listed = (title, items) => items?.length > 0 && el('details', { className: 'sql' }, el('summary', {}, `${title} (${items.length})`),
  el('ul', {}, ...items.map(text => el('li', {}, text))));

