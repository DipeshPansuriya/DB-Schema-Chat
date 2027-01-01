// ---- screens ----

// A small picture of an answer beside the sign-in card. Decoration only, so a screen reader passes over it.
function samplePeek() {
  const bar = name => el('li', {}, el('span', {}, name), el('i', {}));
  const peek = el('div', { className: 'peek' }, el('p', {}, 'Which city has the most customers?'),
    el('ul', {}, bar('Pune'), bar('Delhi'), bar('Surat')));
  peek.setAttribute('aria-hidden', 'true');
  return peek;
}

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
      el('ul', { className: 'points' }, point('Accepts read-only database accounts only'), point('Every query is safety-checked before it runs'),
        point('Result rows are never sent to the model')),
      samplePeek()),
    el('div', { className: 'card' }, el('h2', {}, 'Sign in'), form('Continue', async () => {
      const body = { email: email.value, password: password.value };
      if (open && register.checked) await api('POST', '/auth/register', body);
      localStorage.setItem('dbsc-key', (await api('POST', '/auth/login', body)).key);
      location.hash = '#/workspaces';
    }, emailRow, passwordRow, open ? registerRow : el('p', { className: 'muted' }, here('New accounts are closed on this computer.'))), shortDemoNotice('Demo for sample data only. Type nothing private: the owner of this server can see what you enter. '), themeSwitch())));
}

// `canDelete: false`: the demo made this workspace ready for the account, and the server refuses both removals.
const keptForDemo = 'This workspace was prepared for the demo and cannot be deleted, because the sample could not be connected again.';

// A workspace made by "Try the sample shop" is known by the name the server gives it.
const isSample = w => fromFile(w) && /^Sample shop \(no database\)( \d+)?$/.test(w.name);

// Short words in the row, so that it stays one line; the title and a hidden rest say them in full.
function shortBadge(words, full, tone) {
  const node = badge(words, tone);
  node.title = full;
  node.append(el('span', { className: 'sr' }, full.startsWith(words) ? full.slice(words.length) : `: ${full}`));
  return node;
}

// The card of one workspace: name, state, tables and last question, and what can be done with it.
function spaceCard(w, last) {
  const usable = hasSchema(w) && !w.unread;
  const state = isSample(w) ? badge('Sample')
    : fromFile(w) ? shortBadge('From a file', 'From a file, no database')
    : !w.hasConnection ? badge('Not connected', 'warn')
    : w.unread ? shortBadge('Not read yet', 'Connected, tables not read yet', 'warn') : badge('Ready', 'good');
  const count = w.tableCount ? `${w.tableCount} ${w.tableCount === 1 ? 'table' : 'tables'}${isSample(w) ? ', no rows' : ''}` : 'No tables yet';
  const remove = button('', 'ghost', 'trash', () => deleteBox(w, remove, () => afterDelete(w.name)));
  remove.ariaLabel = `Delete workspace ${w.name}`;
  remove.title = remove.ariaLabel;
  const next = !hasSchema(w) ? 'Next: add the database' : w.unread ? 'Next: read the tables' : 'Ask a question';
  const href = `#/w/${w.id}/${usable ? 'ask' : 'connect'}`;
  // The whole upper part is pressed with a mouse or a finger; the keyboard takes the button under it.
  return el('li', {},
    el('a', { className: 'space', href, tabIndex: -1 },
      el('h3', { title: w.name }, w.name),
      el('span', { className: 'facts-line' }, state, el('span', { className: 'muted small' }, count)),
      last),
    el('div', { className: 'doing' },
      el('a', { className: 'btn go', href, ariaLabel: `${next} in ${w.name}` }, next),
      usable && el('a', { className: 'tables', href: `#/w/${w.id}/review`, ariaLabel: `Your tables in ${w.name}` }, 'Your tables'),
      w.canDelete === false ? info(keptForDemo) : remove));
}

// The last card: the two ways to one more workspace, and the name field that opens in place.
function newCard(own, box) {
  const status = el('div', { role: 'status' });
  own.className = '';
  return el('li', { className: 'new-card' }, el('h3', {}, 'New workspace'),
    el('div', { className: 'new-ways' }, own, hosted ? null : guideSample('', status)), box, status);
}

// A box of the right column: its rows come when they are read, `none` when there are none.
function sideList(id, title, none) {
  const items = el('ul', {});
  const empty = el('p', { className: 'muted small', hidden: true }, none);
  const node = el('section', { className: 'panel' }, el('h2', { id }, title), items, empty);
  node.setAttribute('aria-labelledby', id);
  const fill = rows => {
    items.replaceChildren(...rows);
    empty.hidden = rows.length > 0;
  };
  return [node, fill];
}

// A link to the Chat of a workspace that takes a question with it.
function askLink(id, props, ask, ...children) {
  const link = el('a', { href: `#/w/${id}/ask`, ...props }, ...children);
  link.addEventListener('click', event => { event.preventDefault(); ask(); });
  return link;
}

async function workspaces(view) {
  const list = await api('GET', '/workspaces');
  await Promise.all(list.filter(w => w.hasConnection).map(async w => { w.unread = (await connectionOf(w.id, w))?.schemaRead === false; }));

  // "Add my own database": the name field opens in place.
  const [nameRow, name] = field('New workspace name', { required: true, maxLength: 100, placeholder: 'Shop, Finance, ...' },
    'A workspace is one database.');
  const making = form('Create workspace', async () => {
    const created = await api('POST', '/workspaces', { name: name.value });
    const ai = await api('GET', '/ai');
    location.hash = `#/w/${created.id}/${ai.selected || cloudOf(ai).on ? 'connect' : 'ai'}`;
  }, nameRow);
  // The one filled button of Home is above.
  making.querySelector('button').className = '';
  const box = el('section', { id: 'new-workspace', className: 'card new-workspace', hidden: true }, making);
  const own = button('Add my own database', '', null, () => {
    box.hidden = !box.hidden;
    own.setAttribute('aria-expanded', String(!box.hidden));
    if (!box.hidden) name.focus();
  });
  own.setAttribute('aria-controls', box.id);
  own.setAttribute('aria-expanded', 'false');

  // Read after the screen is drawn; what cannot be read is left out.
  const read = guideRead(list, path => api('GET', path));
  view.classList.add('home');
  const top = firstSteps({ list, own, read });
  view.append(top);
  if (!list.length) {
    // The first visit: the steps have the window to themselves, and the name field opens under the buttons.
    top.classList.add('first');
    top.append(box);
    return;
  }

  const { open } = homeState(list, localStorage.getItem('dbsc-workspace'), hosted);
  // With the next step still at the top, the two ways to a workspace stand there.
  if (!open) top.append(box);
  const lasts = new Map(list.map(w => [w.id, el('span', { className: 'last muted small' }, hasSchema(w) ? '' : 'No questions yet')]));
  const noAi = el('p', { className: 'muted', hidden: true });
  const [recentBox, fillRecent] = sideList('h-recent', 'Recent questions', 'No questions yet.');
  const [savedBox, fillSaved] = sideList('h-saved', 'Saved questions', 'Nothing saved yet.');
  const spaces = el('section', {}, el('h2', { id: 'h-spaces' }, 'Your workspaces'),
    el('ul', { className: 'spaces' }, ...list.map(w => spaceCard(w, lasts.get(w.id))), open ? newCard(own, box) : null));
  spaces.setAttribute('aria-labelledby', 'h-spaces');
  view.append(noAi, el('div', { className: 'cols2' }, spaces, el('div', { className: 'lists' }, recentBox, savedBox)));

  if (!hosted) {
    api('GET', '/ai').then(ai => {
      if (ai.selected || cloudOf(ai).on) return;
      noAi.replaceChildren('No AI model is ready. ', aiLink((open ?? list[0]).id));
      noAi.hidden = false;
    }).catch(() => {});
  }
  read.then(({ recent, saved }) => {
    for (const [id, last] of lasts) {
      const chat = recent.find(c => c.workspace.id === id);
      if (!chat) {
        last.textContent = 'No questions yet';
        continue;
      }
      const asked = `Last question: ${chat.title}`;
      last.replaceChildren(el('span', { className: 'q', title: asked }, asked), el('span', {}, timeWords(chat.lastAt, new Date())));
    }
    fillRecent(recent.slice(0, 5).map(c => {
      const w = c.workspace;
      const words = [el('span', { className: 'q', title: c.title }, c.title),
        el('span', { className: 'muted small' }, [w.name, timeWords(c.lastAt, new Date())].filter(Boolean).join(', '))];
      // The chat itself when its number is known, else its question in the box of Chat.
      if (!c.id) return el('li', {}, askLink(w.id, {}, () => askInChat(w.id, c.title), ...words));
      const link = el('a', { href: `#/w/${w.id}/ask?chat=${c.id}` }, ...words);
      link.addEventListener('click', event => pressedChat(event, w.id, c.id));
      return el('li', {}, link);
    }));
    let running = false;
    const again = q => {
      if (running) return;
      running = true;
      runAgain(q.workspace.id, q.question, savedBox);
    };
    fillSaved(saved.slice(0, 4).map(q => el('li', { className: 'saved' },
      el('span', { className: 'q', title: q.question }, q.question, el('span', { className: 'muted small' }, q.workspace.name)),
      askLink(q.workspace.id, { className: 'btn', ariaLabel: `Run again: ${q.question}` }, () => again(q), 'Run again'))));
  }).catch(() => {});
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

