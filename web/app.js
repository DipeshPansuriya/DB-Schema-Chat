'use strict';
// All database and model text goes in through textContent (createTextNode), never innerHTML.
const main = document.getElementById('view');
const side = document.getElementById('side');

// Public mode, as the app says: the app runs on a server and is a demo.
let hosted = false;
let modeKnown = false;
// A server takes a schema file from its owner alone.
let ownerHere = false;
const takesSchemaFile = () => !hosted || ownerHere;
async function readMode() {
  const answer = await api('GET', '/auth/registration');
  [hosted, modeKnown] = [answer.public === true, true];
  return answer;
}

// The app's own words, for where it runs. Never for text of a database, a model or a person.
const here = text => (hosted ? text.replaceAll('this computer', 'this server').replaceAll('This computer', 'This server') : text);

const DEMO_NOTICE = 'This is a demo for sample data only. Type nothing private. Your uploads, questions and SQL are kept on this server. The owner can reset your password and then see your workspaces. On a saved answer only the dates it names are counted from today, other dates in its SQL stay as saved, and a query that mixes dates, timestamps and written text can return wrong rows.';
const demoNotice = () => hosted && el('p', { className: 'callout warn notice', role: 'note' }, DEMO_NOTICE);

// Above every screen after sign-in: one line, with the whole notice behind it, so that a phone shows the screen.
const shortDemoNotice = () => hosted && el('details', { className: 'notice short-notice' },
  el('summary', {}, 'Demo for sample data only. Type nothing private. Check dates in answers. ', el('span', { className: 'more' }, 'More')), el('p', {}, DEMO_NOTICE));

// The person looking cannot start an engine or add a model: a demo, or an engine on another host.
const away = ai => hosted || ai.engine.remote === true;
const awayTitle = () => (hosted ? 'The AI model of this demo is not available right now.' : 'The AI model is not available right now.');

function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter(c => c !== null && c !== undefined && c !== false));
  return node;
}

// Own line icons (24x24, stroke). Path data only, built with the DOM.
const icons = {
  chat: 'M21 12a8 8 0 0 1-11.6 7.1L4 20.5l1.4-5A8 8 0 1 1 21 12z',
  schema: 'M4 5h16v14H4zM4 10h16M10 10v9',
  plug: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4',
  upload: 'M12 16V4M7 9l5-5 5 5M5 16v3a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-3',
  history: 'M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2',
  settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5',
  logo: 'M4 6c0-4 16-4 16 0s-16 4-16 0v12c0 4 16 4 16 0V6M4 12c0 4 16 4 16 0',
  copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
  edit: 'M4 20h4L19 9l-4-4L4 16zM13 7l4 4',
  play: 'M7 5l12 7-12 7z',
  send: 'M12 19V5M5 12l7-7 7 7',
  plus: 'M12 5v14M5 12h14',
  chip: 'M7 7h10v10H7zM10 7V4M14 7V4M10 20v-3M14 20v-3M7 10H4M7 14H4M20 10h-3M20 14h-3',
  check: 'M5 12.5l4.5 4.5L19 7.5',
  alert: 'M12 4l9 16H3zM12 10v4M12 17.2v.1',
  out: 'M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10',
  admin: 'M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM3 20a6 6 0 0 1 12 0M16 4.3a3.5 3.5 0 0 1 0 6.4M17.5 14.3A6 6 0 0 1 21 20',
};

function icon(name) {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('class', 'icon');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(ns, 'path');
  path.setAttribute('d', icons[name]);
  svg.append(path);
  return svg;
}

async function api(method, path, body, signal) {
  const isFile = body instanceof FormData;
  // The second half of the sign-in: localStorage is apart for each port, the cookie is not.
  const key = localStorage.getItem('dbsc-key');
  let response, text;
  try {
    response = await fetch('/api' + path, {
      method,
      signal,
      headers: { 'X-Requested-With': 'dbsc', ...(key ? { 'X-Dbsc-Key': key } : {}), ...(body && !isFile ? { 'Content-Type': 'application/json' } : {}) },
      body: isFile ? body : body ? JSON.stringify(body) : undefined,
    });
    text = await response.text();
  } catch (error) {
    // No answer at all: the browser's own words ("Failed to fetch") tell a person nothing.
    if (signal?.aborted) throw error;
    throw new Error('The app is not running. Start it, then try again.');
  }
  const data = text ? JSON.parse(text) : null;
  if (response.ok) return data;
  // BAD_LOGIN is a wrong password, typed at sign-in or under Admin: the person stays where they are.
  if (response.status === 401 && data?.error?.code !== 'BAD_LOGIN') {
    // The sign-in this call was made with has ended, so its key goes. A newer one, made meanwhile, stays.
    if (localStorage.getItem('dbsc-key') === key) localStorage.removeItem('dbsc-key');
    location.hash = '#/login';
  }
  const error = new Error(data?.error?.message ?? 'Request failed.');
  error.rights = data?.error?.rights;
  error.code = data?.error?.code;
  throw error;
}

function field(label, props, hint) {
  const input = el(props.tag ?? 'input', {});
  delete props.tag;
  Object.assign(input, props);
  return [el('label', { className: 'field' }, el('span', {}, label), input, hint && el('small', {}, hint)), input];
}

function check(label, checked, hint) {
  const input = el('input', { type: 'checkbox', checked });
  return [el('label', { className: 'check' }, input, el('span', {}, label, hint && el('small', {}, hint))), input];
}

function select(label, options, value) {
  const input = el('select', {}, ...options.map(([v, t]) => el('option', { value: v }, t)));
  input.value = value;
  return [el('label', { className: 'field' }, el('span', {}, label), input), input];
}

function button(label, kind, iconName, onClick) {
  const node = el('button', { type: 'button', className: kind }, iconName && icon(iconName), label && el('span', {}, label));
  if (onClick) node.addEventListener('click', onClick);
  return node;
}

const badge = (text, tone = '') => el('span', { className: `badge ${tone}` }, text);
const card = (title, ...children) => el('section', { className: 'card' }, title && el('h2', {}, title), ...children);
const head = (title, lead, ...actions) => el('div', { className: 'page-head' },
  el('div', {}, el('h1', {}, title), lead && el('p', { className: 'muted' }, lead)), ...actions);

function callout(tone, title, ...children) {
  return el('div', { className: `callout ${tone}` }, icon(tone === 'good' ? 'check' : 'alert'),
    el('div', {}, el('strong', {}, title), ...children));
}

// The control is on the Connection screen of the workspace in the address.
const readLink = () => el('a', { href: `#/w/${location.hash.split('/')[2]}/connect` }, 'Read the schema again');
const readAgain = message => message?.includes('Read the schema again') && el('p', {}, readLink());

// The saved connection, or null when there is none. The workspace says whether there is one, and without one it is not
// asked for: the browser would log the refusal as an error.
const connectionOf = async (id, workspace) => (await workspace).hasConnection
  ? api('GET', `/workspaces/${id}/connection`).catch(() => null) : null;
const notRead = saved => saved && !saved.schemaRead && callout('warn', 'The schema of this database has not been read yet.',
  el('p', {}, readLink()));

function formError(error) {
  return callout('bad', error.message,
    error.code === 'ENGINE_NOT_RUNNING' && !hosted && error.message.includes('Ollama') && el('p', {}, here('Ollama is the program that runs the AI on this computer. Your saved questions still work.')),
    readAgain(error.message), error.rights && el('p', {}, 'Rights found:'),
    error.rights && el('ul', { className: 'rights' }, ...error.rights.map(r => el('li', {}, r))));
}

// Wraps rows in a form with one main button and a live status area. submit returns text or a node, or, for a button
// that works once, a function that gets the button and the status area; the button then stays off.
function form(label, submit, ...rows) {
  const status = el('div', { role: 'status', className: 'status' });
  const action = el('button', { className: 'primary' }, label);
  const node = el('form', {}, ...rows, el('div', { className: 'actions' }, action, status));
  node.addEventListener('submit', async event => {
    event.preventDefault();
    action.disabled = true;
    status.replaceChildren(el('span', { className: 'spinner', ariaHidden: 'true' }), 'Working...');
    let spent = false;
    try {
      const done = await submit();
      spent = typeof done === 'function';
      if (spent) done(action, status);
      else status.replaceChildren(typeof done === 'string' && done ? callout('good', done) : done || '');
    } catch (error) {
      status.replaceChildren(formError(error));
    } finally {
      action.disabled = spent;
    }
  });
  return node;
}

const words = /(--[^\n]*|\/\*[\s\S]*?\*\/)|('(?:[^']|'')*')|\b(\d+(?:\.\d+)?)\b|\b(select|from|where|group|order|by|having|join|left|right|inner|outer|full|cross|on|as|and|or|not|in|is|null|between|like|ilike|case|when|then|else|end|with|union|all|distinct|limit|offset|top|asc|desc|over|partition|exists|interval|cast|fetch|next|rows|only|delete|insert|update|drop|alter|create|truncate|into|values|set)\b|\b([a-z_]+)(?=\()/gi;

function highlight(sql) {
  const code = el('code', {});
  let at = 0;
  for (const m of sql.matchAll(words)) {
    const tone = m[1] ? 'c' : m[2] ? 's' : m[3] ? 'n' : m[4] ? 'k' : 'f';
    code.append(sql.slice(at, m.index), el('span', { className: `tk-${tone}` }, m[0]));
    at = m.index + m[0].length;
  }
  code.append(sql.slice(at));
  return code;
}

function copyButton(text) {
  const node = button('Copy', 'ghost small', 'copy', async () => {
    const label = node.querySelector('span');
    try {
      await navigator.clipboard.writeText(text());
      label.textContent = 'Copied';
    } catch {
      label.textContent = 'Copy failed';
    }
    setTimeout(() => { label.textContent = 'Copy'; }, 1500);
  });
  return node;
}

// ---- where a question goes (ADR 0002) ----

const services = { openrouter: 'OpenRouter', 'ollama-cloud': 'Ollama Cloud' };

// The one place that reads the shape of `cloud` in `GET /ai`. No key is ever in it.
function cloudOf(ai) {
  const c = ai?.cloud ?? {};
  return {
    // The model answers on another computer. In public mode `here` already words that.
    far: ai?.engine?.remote === true && !hosted,
    on: c.on === true, provider: c.provider ?? null, model: c.model ?? null, name: c.name || c.model || '',
    to: services[c.provider] ?? '', notice: c.notice, problem: c.problem ?? null,
    hasKey: id => c.hasKey?.[id] === true,
    offered: c.offered ?? [], // [{ provider, model, name }]
    usage: c.usage ?? {}, // { callsToday, limit, promptTokens, outputTokens, costMicroUsd }
  };
}

// The state of one workspace. `here`: its questions go to the cloud. `kept`: the cloud is on, but not for it.
// Only a stored `false` lets a workspace out.
function whereOf(ai, settings) {
  const cloud = cloudOf(ai);
  const kept = cloud.on && settings?.localOnly !== false;
  const here = cloud.on && !kept;
  return { cloud, kept, here, values: here && settings.shareDataValues === true && settings.shareDataValuesCloud === true };
}

const dollars = micro => `$${(micro / 1e6).toFixed(4)}`;

// The source that wrote an answer, or null for this computer and for a saved question.
function sourceOf(model, cloud) {
  const at = model?.indexOf(':') ?? -1;
  const id = at < 0 ? '' : model.slice(0, at);
  if (!Object.hasOwn(services, id)) return null;
  const tag = model.slice(at + 1);
  return { to: services[id], model: cloud.offered.find(m => m.provider === id && m.model === tag)?.name ?? tag };
}

// A question with two buttons. The one that keeps the data here has the focus; Enter presses it and Escape is the
// same as pressing it. In a window too small for the whole box the focus is on its first part instead, so that it is
// read from the top. The focus goes back to where it was.
function confirmSend(opener, title, paragraphs, yes, far) {
  return new Promise(resolve => {
    const box = el('dialog', {});
    const keep = button(far ? 'Do not send to the cloud' : here('Keep on this computer'), 'primary', null, () => box.close());
    const text = el('div', { id: 'send-text' }, ...paragraphs.map(p => el('p', {}, p)));
    box.append(...[title && el('h2', { id: 'send-title' }, title), text,
      el('div', { className: 'actions' }, keep, button(yes, '', null, () => box.close('yes')))].filter(Boolean));
    box.setAttribute('aria-labelledby', title ? 'send-title' : 'send-text');
    box.addEventListener('close', () => { box.remove(); opener.focus(); resolve(box.returnValue === 'yes'); });
    opener.closest('.page').append(box);
    box.showModal();
    keep.focus();
    if (box.scrollHeight > box.clientHeight) {
      const first = box.firstElementChild;
      first.tabIndex = -1;
      first.focus();
      box.scrollTop = 0;
    }
  });
}

// The line in the side bar. A screen that changes the state draws it again.
let redrawCloudLine = () => {};

async function cloudLine(line, id) {
  const [ai, workspace] = await Promise.all([api('GET', '/ai'), id ? api('GET', `/workspaces/${id}`) : null]);
  // With no workspace on screen the words are about the whole installation.
  const where = whereOf(ai, id ? workspace.settings : { localOnly: false });
  const { to } = where.cloud;
  line.textContent = !where.cloud.on ? ''
    : where.kept && where.cloud.far ? 'This workspace is answered without the cloud, by the AI model on another computer.'
    : where.kept ? here('This workspace is answered on this computer only.')
    : where.values ? here(`Cloud AI is on: ${to}. Questions, schema details and sample values leave this computer.`)
    : here(`Cloud AI is on: ${to}. Questions and schema details leave this computer.`);
  line.hidden = !line.textContent;
}

// ---- shell ----

function themeSwitch() {
  const root = document.documentElement;
  const buttons = [['', 'Auto'], ['light', 'Light'], ['dark', 'Dark']].map(([value, label]) => {
    const node = button(label, '', null, () => {
      if (value) { localStorage.setItem('dbsc-theme', value); root.dataset.theme = value; }
      else { localStorage.removeItem('dbsc-theme'); delete root.dataset.theme; }
      mark();
    });
    node.dataset.value = value;
    return node;
  });
  const mark = () => buttons.forEach(b => b.setAttribute('aria-pressed', String(b.dataset.value === (root.dataset.theme ?? ''))));
  mark();
  return el('div', { className: 'segmented', role: 'group', ariaLabel: 'Theme' }, ...buttons);
}

const brand = () => el('a', { className: 'brand', href: '#/workspaces' }, el('span', { className: 'mark' }, icon('logo')), 'DB Schema Chat');

const tabs = {
  ask: ['Chat', 'chat', ask], review: ['Your tables', 'schema', review], upload: ['Files', 'upload', upload],
  connect: ['Connection', 'plug', connect], history: ['History', 'history', history], settings: ['Settings', 'settings', settings],
  ai: ['AI setup', 'chip', aiSetup], saved: ['Saved', 'check', savedQuestions],
};

async function sidebar(id, tab, page) {
  // One after the other: a sign-in that has ended is found by the first call alone.
  const me = await api('GET', '/auth/me');
  ownerHere = me.isOwner === true;
  const list = await api('GET', '/workspaces');
  const picker = el('select', { ariaLabel: 'Workspace' },
    el('option', { value: '' }, 'All workspaces'), ...list.map(w => el('option', { value: String(w.id) }, w.name)));
  picker.value = id ?? '';
  picker.addEventListener('change', () => { location.hash = picker.value ? `#/w/${picker.value}/${tab ?? 'ask'}` : '#/workspaces'; });
  const signout = button('Sign out', 'ghost small', 'out', async () => {
    if (!mayLeave()) return;
    unsaved = null;
    // Also when the call fails (the app is stopped): this page keeps no key.
    await api('POST', '/auth/logout').catch(() => {});
    localStorage.removeItem('dbsc-key');
    location.hash = '#/login';
  });
  const adminLink = el('a', { href: '#/admin' }, icon('admin'), el('span', {}, 'Admin'));
  if (page === 'admin') adminLink.setAttribute('aria-current', 'page');
  const line = el('p', { className: 'cloudline', role: 'status', hidden: true });
  // Not waited for: the side bar is drawn at once, and a screen says for itself when the app does not answer.
  redrawCloudLine = () => cloudLine(line, id).catch(() => {});
  redrawCloudLine();
  // In a narrow window the side bar is one row, and the rest opens with this button.
  const setMenu = open => {
    side.classList.toggle('open', open);
    menu.setAttribute('aria-expanded', String(open));
  };
  const menu = button('Menu', 'small menu', null, () => setMenu(!side.classList.contains('open')));
  side.onkeydown = event => {
    if (event.key === 'Escape' && side.classList.contains('open')) { setMenu(false); menu.focus(); }
  };
  setMenu(false);
  side.replaceChildren(brand(), menu, picker, line,
    el('nav', { ariaLabel: 'Workspace' }, ...(id ? Object.entries(tabs).filter(([key]) => key !== 'ai').map(([key, [title, glyph]]) => {
      const link = el('a', { href: `#/w/${id}/${key}` }, icon(glyph), el('span', {}, title));
      if (key === tab) link.setAttribute('aria-current', 'page');
      return link;
    }) : []), adminLink),
    el('div', { className: 'account' }, themeSwitch(),
      el('div', { className: 'who' }, el('span', { className: 'avatar', ariaHidden: 'true' }, (me.email ?? '?')[0].toUpperCase()),
        el('span', { className: 'email', title: me.email }, me.email), signout)));
  return me;
}

const fromFile = workspace => !workspace.hasConnection && workspace.schemaSource === 'file';
// Ready to ask: a connection, or a stored schema to write SQL from.
const hasSchema = workspace => workspace.hasConnection || !!workspace.schemaSource;

// First-time setup only: where you are on the way to the first question.
function steps(id, current, done, file) {
  const all = [['ai', 'AI'], ['connect', file ? 'Schema' : 'Connection'], ['upload', 'Files'], ['review', 'Check'], ['ask', 'Ask']];
  return el('ol', { className: 'steps', ariaLabel: 'Setup steps' }, ...all.map(([key, title], i) => {
    const link = el('a', { href: `#/w/${id}/${key}` },
      el('span', { className: 'dot' }, done[key] && key !== current ? icon('check') : String(i + 1)), title);
    if (key === current) link.setAttribute('aria-current', 'step');
    return el('li', { className: done[key] ? 'done' : '' }, link);
  }));
}

async function setupSteps(view, id, current) {
  const [workspace, past, files, ai] = await Promise.all([api('GET', `/workspaces/${id}`),
    api('GET', `/workspaces/${id}/conversations`), api('GET', `/workspaces/${id}/sources`), api('GET', '/ai')]);
  if (!past.length) view.append(steps(id, current, { ai: away(ai) || !!ai.selected || whereOf(ai, workspace.settings).here, connect: hasSchema(workspace), upload: files.length > 0 }, fromFile(workspace)));
}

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
  const [replaceRow, replace] = way('Replace with another file', 'Tables that are not in the new file are removed, with their descriptions.', false);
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
  }, modes, kindRow, drop);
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
  const read = async () => {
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
  const again = card(null, ...[el('p', { className: 'muted' }, 'Reads the tables again with the saved connection. The password is not asked.'),
    form('Read the schema again', read), remove && el('div', { className: 'actions' }, remove),
    workspace.canDelete === false && el('p', { className: 'muted' }, keptForDemo), status].filter(Boolean));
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
  const live = el('div', {}, ...[note, again, warn,
    card(null, form('Test and save', async () => {
      await api('PUT', `/workspaces/${id}/connection`, {
        kind: kind.value, host: host.value, port: Number(port.value), database: database.value,
        username: username.value, password: password.value, useTls: useTls.checked, trustCert: trustCert.checked,
      });
      again.hidden = false;
      // The schema of a file went with the save.
      await refresh();
      return read();
    }, el('div', { className: 'grid' }, kindRow, hostRow, portRow, dbRow, userRow, passwordRow), tlsRow, trustRow))].filter(Boolean));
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
  view.append(
    head('Connection', 'Use a database account that can only read. An account that can change data is refused.',
      saved && badge('Saved', 'good'), unread),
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
    head('Files', 'Add a data dictionary, ER diagram or description so answers use your words.'),
    notRead(saved) || '',
    card(null,
      el('p', { className: 'muted' }, read),
      form('Upload', async () => {
        const data = new FormData();
        data.append('file', file.files[0]);
        const report = await api('POST', `/workspaces/${id}/sources`, data);
        await refresh();
        return callout('good', describe(report), el('p', {}, el('a', { href: `#/w/${id}/review` }, 'See them in Your tables')));
      }, drop)),
    card('Uploaded', files),
    el('p', {}, el('a', { href: `#/w/${id}/review` }, 'Next: check what the app knows')));
  await refresh();
}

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
let unsaved = null;
const mayLeave = () => !unsaved?.() || confirm('You have changes that are not saved. Leave without saving?');

// New tables of a connected database, read from the knowledge screen. The result is said above the screen drawn anew.
function readDatabaseAgain(id) {
  const status = el('div', { role: 'status' });
  const read = button('Read the database again', 'small', null, async () => {
    if (!mayLeave()) return;
    read.disabled = true;
    status.replaceChildren(el('span', { className: 'spinner', ariaHidden: 'true' }), 'Working...');
    try {
      const summary = await api('POST', `/workspaces/${id}/introspect`);
      news = [`${summary.tables} tables and ${summary.joins} joins read.`, changes(summary.differences)];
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
  const tables = doc.tables.map(t => el('details', { className: 'card table-card' },
    el('summary', {}, el('span', { className: 'grow' }, el('code', {}, `${t.schema}.${t.name}`),
      summaryText(t)),
      excludedMark(t), badge(`${t.columns.length} columns`)),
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
  unsaved = () => dirty;
  view.append(node);
}

// ---- AI on this computer ----

const gigabytes = bytes => `${(bytes / 1e9).toFixed(1)} GB`;
const megabytes = bytes => Math.round(bytes / 1e6).toLocaleString('en-US');
const aiLink = id => el('a', { href: `#/w/${id}/ai` }, 'Open AI setup');

// The server refuses these for every other account; the screen only says so.
const ownerOnly = 'Only the first account can change the AI settings.';

// The built-in models and their state. Redraws every second while a download runs; the download itself
// does not need the screen.
function aiModels(onDraw) {
  const node = el('div', { className: 'ai' });
  let timer, problem = null, canChange;

  const act = async work => {
    problem = null;
    try { await work(); } catch (error) { problem = error; }
    await draw();
  };

  const control = (key, label, work) => {
    const b = button(label, 'small', null, () => act(work));
    b.dataset.key = key;
    return b;
  };

  function state(m, ai) {
    const running = ai.engine.state === 'running';
    const download = () => api('POST', `/ai/models/${m.id}/download`);
    if (m.state === 'ready') return [badge('Ready', 'good')];
    if (m.state === 'downloading') {
      return [el('progress', { max: 100, value: m.percent, ariaLabel: `Downloading ${m.name}` }),
        el('small', {}, `${megabytes(m.doneBytes)} of ${megabytes(m.downloadBytes)} MB`),
        canChange && control(`stop-${m.id}`, 'Stop', () => api('DELETE', `/ai/models/${m.id}/download`))];
    }
    if (m.state === 'verifying') return [el('small', {}, el('span', { className: 'spinner', ariaHidden: 'true' }), 'Checking the file...')];
    // Someone else adds the models of a remote engine: there is nothing to press.
    if (m.state === 'not_offered' || (m.state === 'not_installed' && ai.engine.remote && !hosted)) return [el('small', { className: 'why' }, m.message)];
    if (m.state === 'too_little_memory' || m.state === 'not_enough_disk') return [el('small', { className: 'why' }, here(m.message))];
    if (ai.engine.remote) return [];
    if (!running) return [];
    if (m.state === 'failed') return [el('small', { className: 'why bad' }, here(m.message)), canChange && control(`get-${m.id}`, 'Try again', download)];
    return [canChange && control(`get-${m.id}`, `Download ${gigabytes(m.downloadBytes)}`, download)];
  }

  function row(m, ai) {
    const radio = el('input', { type: 'radio', name: 'model', id: `model-${m.id}`, value: m.id,
      checked: ai.selected === m.id, disabled: !canChange || m.state !== 'ready' });
    radio.dataset.key = `model-${m.id}`;
    radio.addEventListener('change', () => act(() => api('PUT', '/ai/selected', { modelId: m.id })));
    const tone = `${ai.selected === m.id ? ' chosen' : ''}${m.state === 'too_little_memory' || m.state === 'not_offered' ? ' blocked' : ''}`;
    return el('li', { className: `model${tone}` }, radio,
      el('div', { className: 'about' }, el('label', { htmlFor: radio.id }, el('strong', {}, m.name), ' ', el('span', { className: 'muted' }, m.model)),
        el('small', {}, away(ai) ? '' : `${m.about} ${gigabytes(m.downloadBytes)}. `,
          el('a', { href: m.licenceUrl, target: '_blank', rel: 'noreferrer' }, `Licence: ${m.licence}`))),
      el('div', { className: 'state' }, ...state(m, ai)));
  }

  async function draw() {
    clearTimeout(timer);
    let ai;
    try {
      canChange ??= (await api('GET', '/ai/options')).canChange;
      ai = await api('GET', '/ai');
    } catch (error) { node.replaceChildren(formError(error)); return; }
    const focused = node.contains(document.activeElement) ? document.activeElement.dataset.key : null;
    const cloudAnswers = node.dataset.out ? node.dataset.out === 'yes' : cloudOf(ai).on;
    const retry = () => el('p', {}, control('retry', 'Try again', () => Promise.resolve()));
    node.replaceChildren(...[
      away(ai)
        ? (ai.engine.state !== 'running' || !ai.selected) && !cloudAnswers && callout('bad', awayTitle(), el('p', {}, 'Saved questions still work. Try again later.'), retry())
        : ai.engine.state !== 'running' && callout('bad', here(ai.engine.message), !cloudAnswers && el('p', {}, here('Start Ollama on this computer, then try again.')), retry()),
      problem && formError(problem),
      !canChange && el('p', { className: 'muted owner-only' }, ownerOnly),
      el('ul', { className: 'models' }, ...ai.models.map(m => row(m, ai))),
      !away(ai) && el('p', { className: 'muted machine' }, here(`This computer: ${ai.machine.memoryGb} GB memory, ${ai.machine.cores} cores. ${ai.machine.message}`)),
    ].filter(Boolean));
    if (focused) node.querySelector(`[data-key="${focused}"]`)?.focus();
    onDraw?.(ai);
    if (node.isConnected && ai.models.some(m => m.state === 'downloading' || m.state === 'verifying')) timer = setTimeout(draw, 1000);
  }

  return [node, draw];
}

// The card "Cloud AI". `changed` gets the new state after each action. An account that may not change the AI settings
// sees the state and the usage, and no control. A redraw happens after an action only, never while a key is typed.
function cloudCard(onDraw) {
  const node = el('div', {});
  let problem = null, canChange, chosen = null, busy = false;

  // One action at a time: turning on asks the service about the key, which can take seconds.
  const act = async work => {
    if (busy) return;
    busy = true;
    problem = null;
    node.append(el('p', { className: 'muted', role: 'status' }, el('span', { className: 'spinner', ariaHidden: 'true' }), 'Working...'));
    try { await work(); } catch (error) { problem = error; }
    busy = false;
    await draw();
    redrawCloudLine();
  };

  const control = (name, label, kind, work) => {
    const b = button(label, kind, null, () => work(b));
    b.dataset.key = name;
    return b;
  };

  function keyRows(cloud, [id, to]) {
    const has = cloud.hasKey(id);
    const title = el('h3', {}, to, ' ', badge(has ? 'Key stored' : 'No key', has ? 'good' : ''));
    if (!canChange) return el('div', {}, title);
    const [row, box] = field(`Key for ${to}`, { type: 'password', required: true, maxLength: 512, autocomplete: 'new-password' },
      id === 'openrouter' ? 'Also set your OpenRouter account to zero data retention only.' : '');
    box.dataset.key = `key-${id}`;
    const save = form('Save key', async () => {
      const typed = box.value;
      box.value = '';
      await api('PUT', `/ai/cloud/keys/${id}`, { key: typed });
      // The card now reads "Key stored"; the keyboard stays at this service.
      await draw();
      node.querySelector(`[data-key="key-${id}"]`)?.focus();
      redrawCloudLine();
    }, row);
    const remove = has && control(`remove-${id}`, 'Remove key', 'small', () => act(() => api('DELETE', `/ai/cloud/keys/${id}`)));
    return el('div', {}, title, save,
      has && el('p', {}, remove), has && el('p', { className: 'muted' }, `After removing it, revoke the key at ${to} as well.`));
  }

  function choice(cloud) {
    if (!cloud.offered.length) return el('p', {}, 'No cloud model has been tested yet.');
    const [row, pick] = select('Cloud model', cloud.offered.map((m, i) => [String(i), `${m.name}, ${services[m.provider]}`]), '0');
    const used = cloud.offered.findIndex(m => m.provider === (chosen?.provider ?? cloud.provider) && m.model === (chosen?.model ?? cloud.model));
    pick.value = String(Math.max(used, 0));
    pick.dataset.key = 'cloud-model';
    pick.disabled = !canChange;
    const need = el('p', { className: 'muted' });
    const on = control('cloud-on', cloud.on ? 'Use this model' : 'Turn on', 'primary', async opener => {
      const entry = cloud.offered[pick.value];
      const to = services[entry.provider];
      const model = entry.name;
      const yes = await confirmSend(opener, 'Turn on a cloud model?', [
        cloud.far ? `Workspaces that allow it will be answered by ${model} at ${to}, over the internet. No workspace uses the cloud until its owner allows it in Settings.`
          : here(`Workspaces that allow it will be answered by ${model} at ${to}, over the internet, not on this computer. Every workspace stays on this computer until its owner allows the cloud for it in Settings.`),
        'With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL.',
        'Lists of column values are not sent. The owner of a workspace can allow them in its Settings.',
        'The app never sends result rows, the database address or login, or the SQL of a view. Descriptions, meanings and questions are sent as written, so a name or number typed into them is sent too.',
        `What was sent cannot be taken back. ${to} charges your account for each question, and its terms decide what it keeps.`,
        'Saved questions are still answered here, with nothing sent.',
      ], 'Turn on', cloud.far);
      if (yes) await act(() => api('PUT', '/ai/cloud', { on: true, provider: entry.provider, model: entry.model, notice: cloud.notice }));
    });
    const ready = () => {
      const entry = cloud.offered[pick.value];
      chosen = entry;
      on.disabled = !cloud.hasKey(entry.provider);
      need.textContent = on.disabled ? `Save a key for ${services[entry.provider]} first.` : '';
      need.hidden = !on.disabled;
      // Nothing to change while the chosen model is the one in use.
      on.hidden = cloud.on && entry.provider === cloud.provider && entry.model === cloud.model;
    };
    pick.addEventListener('change', ready);
    ready();
    return el('div', {}, row, canChange && need, canChange && el('p', {}, on));
  }

  function usage({ callsToday, limit, promptTokens, outputTokens, costMicroUsd }) {
    const number = value => (value ?? 0).toLocaleString('en-US');
    return el('dl', { className: 'facts' }, el('dt', {}, 'Cloud questions today'), el('dd', {}, `${number(callsToday)} of ${number(limit)}`),
      el('dt', {}, 'Tokens, last 30 days'), el('dd', {}, `${number(promptTokens)} in, ${number(outputTokens)} out`),
      costMicroUsd != null && el('dt', {}, 'Reported cost, last 30 days'), costMicroUsd != null && el('dd', {}, dollars(costMicroUsd)));
  }

  async function draw() {
    let ai;
    try {
      canChange ??= (await api('GET', '/ai/options')).canChange;
      ai = await api('GET', '/ai');
    } catch (error) { node.replaceChildren(formError(error)); return; }
    const cloud = cloudOf(ai);
    const focused = node.contains(document.activeElement) ? document.activeElement.dataset.key : null;
    node.replaceChildren(...[
      cloud.problem && callout('warn', cloud.problem),
      problem && formError(problem),
      el('p', {}, cloud.on ? `On: ${cloud.name} at ${cloud.to}.`
        : cloud.far ? 'Off. Every question is answered by the AI model on another computer.' : here('Off. Every question is answered on this computer.')),
      !canChange && el('p', { className: 'muted owner-only' }, ownerOnly),
      cloud.on && canChange && el('p', {}, control('cloud-off', 'Turn off', '', () =>
        act(() => api('PUT', '/ai/cloud', { on: false, provider: cloud.provider, model: cloud.model, notice: cloud.notice })))),
      choice(cloud),
      ...Object.entries(services).map(service => keyRows(cloud, service)),
      usage(cloud.usage),
      el('p', { className: 'muted' }, 'The daily limit is shared by all accounts.'),
    ].filter(Boolean));
    if (focused) (node.querySelector(`[data-key="${focused}"]:not([hidden]):not(:disabled)`)
      ?? node.querySelector('[data-key="cloud-off"], [data-key="cloud-model"]'))?.focus();
    onDraw(ai);
  }

  return [card('Cloud AI', node), draw];
}

async function aiSetup(view, id) {
  const next = button('Continue', 'primary', null, async () => {
    const workspace = await api('GET', `/workspaces/${id}`);
    location.hash = `#/w/${id}/${hasSchema(workspace) ? 'ask' : 'connect'}`;
  });
  next.disabled = true;
  const { settings } = await api('GET', `/workspaces/${id}`);
  const lead = el('p', { className: 'muted' });
  const title = el('h1', {}, 'Set up the AI');
  // Where the person cannot set the model up, the step only shows its state.
  const gate = ai => {
    title.textContent = away(ai) ? 'The AI model' : 'Set up the AI';
    next.disabled = !(ai.selected || cloudOf(ai).on);
    if (away(ai)) next.disabled = false;
  };
  const [models, draw] = aiModels(gate);
  // The words are about the whole installation, and name sample values when this workspace sends them.
  const [cloud, drawCloud] = cloudCard(ai => {
    const where = whereOf(ai, settings);
    const { to, name: model } = where.cloud;
    lead.textContent = !where.cloud.on && away(ai)
      ? `The AI runs on ${hosted ? 'a server set up for this demo' : 'another computer, set by the person who runs this app'}. Your questions${settings.shareDataValues ? ', details of your schema and the value lists of columns' : ' and details of your schema'} are sent to it. Result rows are not sent.`
      : !where.cloud.on
      ? here('The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections.')
      : where.values
        ? `The AI is ${model} at ${to}. Your questions, details of your schema and sample values are sent over the internet. Result rows are not sent.`
        : `The AI is ${model} at ${to}. Your questions and details of your schema are sent over the internet. Result rows are not sent.`;
    gate(ai);
  });
  await setupSteps(view, id, 'ai');
  view.append(el('div', { className: 'page-head' }, el('div', {}, title, lead)),
    card(null, models), cloud, el('div', { className: 'actions end' }, next));
  await Promise.all([draw(), drawCloud()]);
}

// The end of Settings: the same box as under Admin.
function deleteCard(id, workspace) {
  if (workspace.canDelete === false) return card('Delete this workspace', el('p', { className: 'muted' }, keptForDemo));
  const drop = button('Delete workspace', 'small', null, () => deleteBox({ ...workspace, id }, drop, () => afterDelete(workspace.name)));
  return card('Delete this workspace', el('p', {}, 'Removes this workspace from the app. Your database is not touched.'), drop);
}

async function settings(view, id) {
  const [workspace, { options: o, defaults: d, canChange }, ai] = await Promise.all(
    [api('GET', `/workspaces/${id}`), api('GET', '/ai/options'), api('GET', '/ai')]);
  const { settings: s } = workspace;
  let where = whereOf(ai, s);
  // What the screen last showed as stored: the server opens nothing when it has changed since.
  let shown = s;
  const { cloud } = where;
  const { to, name: model } = cloud;
  const notes = ai => ai.models.filter(m => m.state === 'ready' && m.message).map(m => here(` ${m.name}: ${m.message}`)).join('');
  const engine = el('p', { className: 'muted engine' });
  const showEngine = ai => { engine.textContent = away(ai)
    ? `AI model: ${ai.engine.state === 'running' && ai.selected ? 'available' : 'not available right now'}.`
    : `Engine: Ollama ${ai.engine.version ?? '(not running)'}.${notes(ai)}`; };
  const [models, draw] = aiModels(showEngine);
  // The "start Ollama" line is for a workspace answered here.
  models.dataset.out = where.here ? 'yes' : 'no';
  const slider = (label, max, value, standard) => {
    const [row, input] = field(label, { type: 'number', min: 1, max, value, required: true }, `Default: ${standard}.`);
    const range = el('input', { type: 'range', min: 1, max, value, ariaLabel: `${label} slider` });
    // The label element names its first control only, which is the slider.
    input.ariaLabel = label;
    range.addEventListener('input', () => { input.value = range.value; });
    input.addEventListener('input', () => { range.value = input.value; });
    row.classList.add('slider');
    row.insertBefore(range, input);
    return [row, input];
  };
  const [rowsRow, maxRows] = slider('Max rows', 5000, s.maxRows, 500);
  const [timeoutRow, timeout] = slider('Query timeout (seconds)', hosted ? 30 : 300, s.timeoutSeconds, 30);
  // Its hint is written by `explain`, which follows the boxes.
  const [shareRow, share] = check('Share data values with the AI', s.shareDataValues, ' ');
  const [localRow, localOnly] = check(cloud.far ? 'Answer this database without the cloud' : here('Answer this database on this computer only'), s.localOnly !== false);
  const [valuesRow, cloudValues] = check('Also send sample values to the cloud model', s.shareDataValuesCloud === true);
  const localNote = el('p', { className: 'muted', role: 'status' });
  const explain = () => {
    localNote.textContent = localOnly.checked && cloud.far
      ? `Nothing about this database is sent to ${to}. Questions are answered by the AI model on another computer.`
      : localOnly.checked
      ? here(`Nothing about this database is sent to ${to}. Questions are answered by the AI on this computer.`)
      : `Questions about this database are sent to ${to}, with the names and meanings of its tables and columns. Result rows are never sent.`;
    cloudValues.disabled = localOnly.checked;
    shareRow.querySelector('small').textContent = (!cloud.on || localOnly.checked) && cloud.far
      ? 'Sample values. They only reach the AI model on another computer. Default: on.'
      : !cloud.on || localOnly.checked
      ? here('Sample values. They only reach the AI on this computer. Default: on.')
      : share.checked && cloudValues.checked
        ? `Sample values. They are sent to ${to} with your questions. Default: on.`
        : `Sample values. They are not sent to ${to} unless you also tick the box below. Default: on.`;
  };
  // A box that lets data out is put back first, and set only after a yes. It counts after Save.
  const lets = (box, out, title, paragraph) => box.addEventListener('change', async () => {
    if (box.checked !== out) return explain();
    box.checked = !out;
    box.checked = await confirmSend(box, title, [paragraph], 'Allow', cloud.far) ? out : !out;
    explain();
  });
  lets(localOnly, false, `Send questions about this database to ${to}?`,
    'With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL. What was sent cannot be taken back.');
  lets(cloudValues, true, null,
    `Sample values from this database, such as names of statuses, places or products, will be sent to ${to} with your questions. This cannot be taken back.`);
  share.addEventListener('change', explain);
  explain();

  // App-wide AI options.
  const number = (label, key, min, max, automatic) => {
    const [row, input] = field(label, { type: 'number', min, max, value: o[key] ?? '', required: !automatic },
      automatic ? 'Empty: automatic.' : `Default: ${d[key]}.`);
    return { key, row, input };
  };
  const numbers = [
    number('Longest answer (tokens)', 'maxOutputTokens', 128, 32768), number('Context size (tokens)', 'contextTokens', 2048, 262144),
    number('AI time limit (seconds)', 'modelTimeoutSeconds', 10, 3600), number('Repair attempts', 'maxRepairs', 0, 3),
    number('Processor threads', 'threads', 1, 256, true), number('GPU layers (0: processor only)', 'gpuLayers', 0, 999, true),
  ];
  const [aliveRow, keepAlive] = field('Keep the model loaded', { required: true, pattern: '0|[1-9][0-9]{0,3}[smh]', value: o.keepAlive },
    `For example 30s, 10m, 1h or 0. Default: ${d.keepAlive}.`);
  const [thinkRow, think] = check('Let the model think first', o.think, 'Much slower on small computers. Default: off.');
  for (const input of [...numbers.map(n => n.input), keepAlive, think]) input.disabled = !canChange;
  const note = el('span', { className: 'muted', role: 'status' });
  const reset = button('Reset to defaults', 'small', null, () => {
    const appWide = canChange ? [[keepAlive, d.keepAlive], ...numbers.map(n => [n.input, d[n.key] ?? ''])] : [];
    for (const [input, value] of [[maxRows, 500], [timeout, 30], ...appWide]) {
      input.value = value;
      input.dispatchEvent(new Event('input'));
    }
    share.checked = true;
    localOnly.checked = true;
    cloudValues.checked = false;
    explain();
    if (canChange) think.checked = d.think;
    note.textContent = 'Press Save to keep them.';
  });
  // While the cloud is on, the switch for sample values stands with the two boxes it belongs to.
  const goes = cloud.on && card('Where questions are answered', localRow, localNote, shareRow, valuesRow);
  const advanced = el('details', { className: 'card advanced' }, el('summary', {}, 'Advanced'),
    !cloud.on && shareRow, el('h3', {}, 'How the AI runs'), el('p', { className: 'muted' }, cloud.far ? `These apply to every workspace of this app.${canChange ? '' : ` ${ownerOnly}`}` : here(`These apply to every workspace on this computer.${canChange ? '' : ` ${ownerOnly}`}`)),
    el('div', { className: 'grid' }, ...numbers.map(n => n.row), aliveRow), thinkRow, engine,
    el('div', { className: 'actions' }, reset, note));
  // A wrong value in the closed part must not stop Save silently.
  advanced.addEventListener('invalid', () => { advanced.open = true; }, true);

  const about = el('p', { className: 'muted' });
  const say = () => {
    about.textContent = where.here ? `Answers come from ${model} at ${to}. The models below are not used while the cloud is on.`
      : cloud.far ? 'Runs on another computer. Choosing a model applies at once, from the next question.'
      : here('Runs on this computer. Choosing a model applies at once, from the next question.');
    if (where.kept) about.append(' ', cloud.far ? 'Workspaces that do not use the cloud use the model chosen below.' : here('Workspaces kept on this computer use the model chosen below.'));
  };
  say();

  view.append(head('Settings', 'The AI, and how far a query may go.'), form('Save', async () => {
    const options = Object.fromEntries(numbers.map(n => [n.key, n.input.value === '' ? null : Number(n.input.value)]));
    try {
      // Another tab may have changed the cloud since this screen was drawn: a yes for one service is none for another.
      if (!localOnly.checked && cloud.on) {
        const now = cloudOf(await api('GET', '/ai'));
        if (now.on && (now.provider !== cloud.provider || now.notice !== cloud.notice)) {
          throw Object.assign(new Error('The cloud settings changed. Reload this page, then save.'), { code: 'STALE' });
        }
      }
      // First the save that can be refused: a refused one changes nothing, also not the AI options.
      shown = await api('PUT', `/workspaces/${id}/settings`, {
        maxRows: Number(maxRows.value), timeoutSeconds: Number(timeout.value), shareDataValues: share.checked,
        shareDataValuesCloud: cloudValues.checked, localOnly: localOnly.checked,
        // The notice and the stored switches this screen showed: the server refuses to let data out under any other.
        notice: cloud.notice,
        shown,
      });
    } catch (error) {
      // The boxes are of before: Reload reads the stored settings and draws them again.
      if (error.code !== 'STALE') throw error;
      return el('div', {}, formError(error), el('p', {}, button('Reload', 'small', null, () => route())));
    }
    where = whereOf(ai, { shareDataValues: share.checked, shareDataValuesCloud: cloudValues.checked, localOnly: localOnly.checked });
    say();
    models.dataset.out = where.here ? 'yes' : 'no';
    redrawCloudLine();
    try {
      if (canChange) await api('PUT', '/ai/options', { ...options, keepAlive: keepAlive.value, think: think.checked });
    } catch (error) {
      return el('div', {}, callout('warn', 'The workspace settings were saved. The AI options were not.'), formError(error));
    }
    await draw();
    return 'Saved.';
  }, ...[goes, card('AI', about, el('p', {}, aiLink(id)), models),
    card('Limits', el('div', { className: 'grid' }, rowsRow, timeoutRow)), advanced].filter(Boolean)), deleteCard(id, workspace));
  await draw();
}

const statuses = {
  answered: ['Answered', 'good'], clarify: ['Needs your input', 'accent'], cannot_answer: ['Cannot answer', 'warn'],
  blocked: ['Not run', 'bad'], failed: ['Failed', 'bad'], not_run: ['Draft, not run', 'warn'],
};
const numeric = /^(u?int|tinyint|smallint|bigint|numeric|decimal|float|double|real|money|smallmoney|serial|bigserial)/i;

// Display only: six or more zeros at the end of a fraction are left out, so that money and counts stay as they are.
// The exact value stays in the cell's title, and the SQL is untouched.
const LONG_ZEROS = /^(-?\d+)\.(\d*[1-9])?0{6,}$/;
const shorter = value => value.replace(LONG_ZEROS, (_, whole, part) => (part ? `${whole}.${part}` : whole));

function resultTable(answer) {
  if (!answer.columns?.length) return null;
  const right = answer.columns.map(c => numeric.test(c.type ?? ''));
  // A single empty value is an answer with nothing in it, said in words.
  const none = answer.rows.length === 1 && answer.columns.length === 1 ? 'no data' : 'null';
  const cell = (tag, i, exact) => {
    const text = tag === 'td' && right[i] && exact != null ? shorter(exact) : exact;
    return el(tag, { className: right[i] ? 'num' : '', ...(text === exact ? {} : { title: exact }) },
      text ?? el('span', { className: 'muted' }, none));
  };
  const count = `${answer.rows.length} ${answer.rows.length === 1 ? 'row' : 'rows'}`;
  return el('figure', { className: 'result' },
    el('div', { className: 'scroll', tabIndex: 0, role: 'region', ariaLabel: 'Query result' }, el('table', {},
      el('thead', {}, el('tr', {}, ...answer.columns.map((c, i) => cell('th', i, c.name)))),
      el('tbody', {}, ...answer.rows.map(r => el('tr', {}, ...r.map((v, i) => cell('td', i, v))))))),
    el('figcaption', {}, count + (answer.ms ? ` in ${answer.ms} ms` : ''),
      answer.truncated && badge(`Cut at ${answer.rows.length} rows.`, 'warn')));
}

function outcome(answer) {
  return el('div', {},
    answer.reason && callout('bad', answer.status === 'blocked' ? `Not run: ${answer.reason}` : answer.reason, readAgain(answer.reason)),
    resultTable(answer));
}

function details(d) {
  if (!d) return null;
  const seconds = ms => `${(ms / 1000).toFixed(1)} s`;
  const facts = [
    ['Sent to the model', `${d.promptChars.toLocaleString()} characters`],
    [`Tables sent (${d.tableCount})`, d.tables.join(', ')],
    d.promptTokens != null && ['Tokens', `${d.promptTokens} in, ${d.outputTokens ?? '?'} out`],
    ['Model time', `${seconds(d.modelMs)}${d.modelCalls > 1 ? ` in ${d.modelCalls} calls` : ''}`],
    d.promptMs != null && ['Of which', `loading ${seconds(d.loadMs ?? 0)}, reading ${seconds(d.promptMs)}, writing ${seconds(d.outputMs ?? 0)}`],
    d.dbMs != null && ['Database time', seconds(d.dbMs)],
  ].filter(Boolean);
  return el('details', { className: 'sql' }, el('summary', {}, 'Details'),
    el('dl', { className: 'facts' }, ...facts.flatMap(([name, value]) => [el('dt', {}, name), el('dd', {}, value)])));
}

// "This is correct" saves the question of a shown result; only the first turn of a chat can be saved.
function correct(id, answer, first, sql) {
  if (answer.model === 'saved' || !answer.columns?.length) return null;
  if (!first) return el('p', { className: 'muted' }, 'To save a question, ask it in a new chat.');
  return form('This is correct', async () => {
    const { replaced } = await api('POST', `/workspaces/${id}/examples`, { messageId: answer.messageId, sql });
    return (action, status) => {
      action.textContent = 'Saved';
      const link = el('a', { href: `#/w/${id}/saved` }, 'See saved questions');
      status.replaceChildren(callout('good', replaced ? 'Saved. It replaced an older saved question.'
        : 'Saved. The same question is now answered without the AI.'), link);
      // The button is off now, so the keyboard goes on from the link.
      link.focus();
    };
  });
}

// What the running question does now, from one progress answer. The app cannot tell loading the model from reading.
function stageText(p) {
  if (p.stage === 'waiting') return `Waiting: the AI is answering another question... ${p.seconds} s`;
  if (p.stage === 'database') return `Running the query... ${p.seconds} s`;
  if (p.attempt > 1) return `Trying another way... ${p.seconds} s`;
  return p.chars ? `Writing the query... ${p.seconds} s, ${p.chars} characters so far` : `Reading your question... ${p.seconds} s`;
}

// Questions with one of these words are usually answered wrongly (PLAN.md, "After 11.7").
const hard = /\b(compare|growth|running|rank|never|without)\b/i;

// The waiting bubble: the stage, elapsed time and the usual time, with a way to stop.
function waitingFor(id, text, bubble, cancel, goesOut, far) {
  const label = el('span', {}, 'Starting...');
  const usual = el('p', { className: 'muted', hidden: true });
  const node = el('article', {}, bubble(text), el('div', { className: 'answer' },
    el('p', { className: 'muted' }, el('span', { className: 'spinner' }), label), usual,
    el('div', { className: 'skeleton' }), el('div', { className: 'skeleton short' }),
    button('Cancel', 'small', null, () => cancel.abort())));
  const timer = setInterval(async () => {
    if (!node.isConnected) return;
    const p = await api('GET', `/workspaces/${id}/progress`).catch(() => null);
    if (!p?.running) return;
    const inView = node.getBoundingClientRect().bottom <= innerHeight;
    label.textContent = stageText(p);
    usual.textContent = goesOut || far ? `Usually about ${p.typicalSeconds} s.` : here(`Usually about ${p.typicalSeconds} s on this computer.`);
    // Past the usual time the line would make the app look stuck.
    usual.hidden = !(p.typicalSeconds > 0) || p.seconds > p.typicalSeconds;
    // New lines push Cancel down; follow them, unless the user has scrolled away.
    if (inView) node.scrollIntoView({ block: 'nearest' });
  }, 1000);
  return [node, () => { clearInterval(timer); node.remove(); }];
}

// ---- names in SQL ----
// Which stored tables and columns a SQL text names. A reading aid for the screen, not a safety check.
const reserved = new Set(('all and any apply array as asc between both by case cast check collate column cross current default desc distinct'
  + ' else end escape except exists false fetch filter following for from full group having ilike in inner intersect interval into is'
  + ' join lateral leading left like limit natural not null nulls offset on only or order outer over partition preceding right rows'
  + ' select some symmetric then to top trailing true unbounded union unique using when where window with within').split(' '));
// Their first word inside the brackets is a part of a date, not a column.
const dateWords = new Set(['extract', 'datepart', 'dateadd', 'datediff', 'datename', 'datetrunc', 'date_part']);

function sqlTokens(sql) {
  const found = [];
  const rules = [
    ['skip', /\s+|--[^\n]*/y],
    ['string', /[eE]'(?:[^'\\]|\\[\s\S]|'')*'?|[nN]?'(?:[^']|'')*'?/y],
    ['string', /\$([A-Za-z_]*)\$[\s\S]*?(?:\$\1\$|$)/y],
    ['quoted', /"(?:[^"]|"")*"|\[(?:[^\]]|\]\])*\]/y],
    ['number', /\d+(?:\.\d+)?/y],
    ['word', /[\p{L}_@#][\p{L}\p{N}_$#]*/uy],
    ['punct', /[\s\S]/y],
  ];
  for (let at = 0; at < sql.length;) {
    // Block comments nest in PostgreSQL.
    if (sql.startsWith('/*', at)) {
      let depth = 0;
      do {
        const step = sql.startsWith('/*', at) ? 1 : sql.startsWith('*/', at) ? -1 : 0;
        depth += step;
        at += step ? 2 : 1;
      } while (depth && at < sql.length);
      continue;
    }
    for (const [kind, rule] of rules) {
      rule.lastIndex = at;
      const m = rule.exec(sql);
      if (!m) continue;
      at = rule.lastIndex;
      if (kind === 'skip') break;
      const text = kind !== 'quoted' ? m[0] : m[0].slice(1, -1).replaceAll(m[0][0] === '"' ? '""' : ']]', m[0][0] === '"' ? '"' : ']');
      found.push({ kind, text, word: kind === 'word' ? text.toLowerCase() : '' });
      break;
    }
  }
  return found;
}

// Dotted names become one token: `a.b`, `[a].[b]`, `t.*`.
function sqlNames(tokens) {
  const isName = t => t?.kind === 'quoted' || (t?.kind === 'word' && !reserved.has(t.word));
  const out = [];
  for (let i = 0; i < tokens.length; i++) {
    if (!isName(tokens[i])) { out.push(tokens[i]); continue; }
    const name = { kind: 'name', parts: [tokens[i].text], quoted: tokens[i].kind === 'quoted', star: false };
    while (tokens[i + 1]?.text === '.' && tokens[i + 2]) {
      const next = tokens[i + 2];
      if (next.text === '*') name.star = true;
      else if (next.kind === 'word' || next.kind === 'quoted') name.parts.push(next.text);
      else break;
      i += 2;
      if (name.star) break;
    }
    out.push(name);
  }
  return out;
}

const same = (a, b) => a.toLowerCase() === b.toLowerCase();

function namedInSql(sql, doc) {
  const tokens = sqlNames(sqlTokens(sql));
  const known = [...(doc.tables ?? []).map(item => ({ item, view: false })), ...(doc.views ?? []).map(item => ({ item, view: true }))];
  const named = new Map(); // item -> { item, view, all, columns: Set }
  const aliases = new Map();
  const cte = new Set();
  const gone = [];
  const used = new Set(); // tokens that are a table, an alias or the name of a CTE
  const matching = parts => {
    const [table, schema] = [parts.at(-1), parts.at(-2)];
    return known.filter(k => same(k.item.name, table) && (!schema || !k.item.schema || same(k.item.schema, schema)));
  };
  const entry = k => {
    if (!named.has(k.item)) named.set(k.item, { ...k, all: false, columns: new Set() });
    return named.get(k.item);
  };

  // `x AS (` or `x (a, b) AS (` after WITH or a comma.
  tokens.forEach((t, i) => {
    if (t.kind !== 'name' || !['with', 'recursive'].includes(tokens[i - 1]?.word) && tokens[i - 1]?.text !== ',') return;
    let at = i + 1;
    if (tokens[at]?.text === '(') while (at < tokens.length && tokens[at++].text !== ')');
    if (tokens[at]?.word === 'as' && tokens[at + 1]?.text === '(') {
      cte.add(t.parts[0].toLowerCase());
      used.add(t);
    }
  });

  // The tables: what follows FROM, JOIN, APPLY, or a comma of a FROM list. One frame for each open bracket.
  const frames = [{ fn: '', list: false }];
  let expect = false;
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    const frame = frames.at(-1);
    if (t.text === '(' && t.kind === 'punct') {
      frames.push({ fn: tokens[i - 1]?.parts?.at(-1).toLowerCase() ?? '', list: false });
      expect = false;
    } else if (t.text === ')' && t.kind === 'punct') {
      if (frames.length > 1) frames.pop();
      expect = false;
    } else if (t.word === 'from' && !['extract', 'trim', 'substring', 'overlay'].includes(frame.fn) && tokens[i - 1]?.word !== 'distinct'
      || t.word === 'join' || t.word === 'apply') {
      expect = frame.list = true;
    } else if (t.text === ',' && frame.list) {
      expect = true;
    } else if (['where', 'group', 'order', 'having', 'union', 'except', 'intersect', 'select', 'window', 'limit'].includes(t.word)) {
      expect = frame.list = false;
    } else if (expect && t.kind === 'name') {
      expect = false;
      if (tokens[i + 1]?.text === '(') continue; // a function that gives rows
      used.add(t);
      const local = t.parts.length === 1 && cte.has(t.parts[0].toLowerCase());
      const matches = local ? [] : matching(t.parts);
      if (!local && !matches.length) gone.push(t.parts.join('.'));
      const found = matches.map(entry);
      const alias = tokens[i + (tokens[i + 1]?.word === 'as' ? 2 : 1)];
      if (alias?.kind === 'name') {
        aliases.set(alias.parts[0].toLowerCase(), found);
        used.add(alias);
      }
    } else if (t.word !== 'only' && t.word !== 'lateral') {
      expect = false;
    }
  }

  // The columns.
  const add = (entries, column) => entries.forEach(e => {
    const hit = (e.item.columns ?? []).find(c => same(c.name, column));
    if (hit) e.columns.add(hit);
  });
  const open = [];
  let closedTop = false;
  tokens.forEach((t, i) => {
    const before = tokens[i - 1];
    if (t.kind === 'punct' && t.text === '(') open.push(before?.word || before?.parts?.at(-1).toLowerCase() || '');
    if (t.kind === 'punct' && t.text === ')') closedTop = open.pop() === 'top';
    const afterTop = before?.kind === 'number' && (tokens[i - 2]?.word === 'top' || tokens[i - 2]?.text === '(' && tokens[i - 3]?.word === 'top')
      || before?.text === ')' && closedTop;
    if (t.text === '*' && t.kind === 'punct') {
      if (['select', 'distinct', 'all'].includes(before?.word) || before?.text === ',' || afterTop) named.forEach(e => { e.all = true; });
      return;
    }
    if (t.kind !== 'name' || used.has(t) || tokens[i + 1]?.text === '(' || tokens[i + 1]?.kind === 'string') return;
    const column = t.parts.at(-1);
    if (t.star || t.parts.length > 1) {
      const owner = t.star ? t.parts : t.parts.slice(0, -1);
      const entries = aliases.get(owner.at(-1).toLowerCase()) ?? matching(owner).filter(k => named.has(k.item)).map(entry);
      if (t.star) entries.forEach(e => { e.all = true; });
      else add(entries, column);
      return;
    }
    // A new name given to a value: `AS total`, or `sum(x) total`.
    if (before?.word === 'as' || before?.word === 'end' || (!afterTop && (['name', 'number', 'string'].includes(before?.kind) || before?.text === ')'))) return;
    if (before?.text === '(' && dateWords.has(open.at(-1))) return;
    add([...named.values()], column);
  });

  return {
    tables: [...named.values()].map(e => ({ ...e, columns: (e.item.columns ?? []).filter(c => e.all || e.columns.has(c)) })),
    gone,
  };
}
// ---- end of names in SQL ----

const changedElsewhere = 'This was changed somewhere else. Close the table, open it and try again.';
const notStored = 'Not in the stored tables any more.';
const changedOnScreen = 'This was changed somewhere else, so nothing was saved. What you typed is still here: copy it, reload the page and change it again.';
const wrongJoinNote = 'A wrong join is no longer suggested to the model. SQL that uses it is not refused.';
const tableIn = (doc, { schema, name }) => doc.tables.find(t => t.schema === schema && t.name === name);

// Changes one meaning in the document as stored now. `find` picks the table or column, `shown` is the text the person
// was looking at: another one there now means someone else wrote it meanwhile, and it stays.
async function saveMeaning(id, find, shown, text) {
  const { version, doc } = await api('GET', `/workspaces/${id}/knowledge`);
  const target = find(doc);
  if (!target) throw new Error(notStored);
  if (target.meaning !== shown) throw new Error(changedElsewhere);
  target.meaning = text;
  target.origin = 'user';
  try {
    await api('PUT', `/workspaces/${id}/knowledge`, { version, doc });
  } catch (error) {
    throw error.code === 'STALE' ? new Error(changedElsewhere) : error;
  }
  return doc;
}

// Marks one join of the document as stored now wrong, or right again.
async function saveJoin(id, { from, to }, excluded) {
  const { version, doc } = await api('GET', `/workspaces/${id}/knowledge`);
  const target = doc.joins.find(j => j.from === from && j.to === to);
  if (!target) throw new Error('This join is not stored any more.');
  target.excluded = excluded;
  try {
    await api('PUT', `/workspaces/${id}/knowledge`, { version, doc });
  } catch (error) {
    throw error.code === 'STALE' ? new Error(changedElsewhere) : error;
  }
  return doc;
}

// One meaning with the line that says where it came from, and with `save` an Edit that changes it in place.
function described(name, item, origin, workspace, save) {
  const body = el('div', {});
  const show = () => {
    const edit = save && button('Edit', 'ghost small', 'edit', open);
    if (edit) edit.ariaLabel = `Edit the description of ${name}`;
    body.replaceChildren(...[item.meaning && el('p', {}, item.meaning),
      el('small', { className: 'source' }, sourceLabel(origin(), item.meaning, workspace, item.file)), edit].filter(Boolean));
    return edit;
  };
  function open() {
    const input = el('textarea', { rows: 2, value: item.meaning, ariaLabel: `Meaning of ${name}` });
    const status = el('div', { role: 'status' });
    const keep = el('button', { className: 'primary small' }, 'Save');
    const close = () => show().focus();
    const editor = el('form', {}, input, el('div', { className: 'toolbar' }, keep, button('Cancel', 'small', null, close)), status);
    editor.addEventListener('keydown', event => { if (event.key === 'Escape') close(); });
    editor.addEventListener('submit', async event => {
      event.preventDefault();
      keep.disabled = true;
      try {
        await save(item.meaning, input.value);
        item.meaning = input.value;
        origin = () => 'user';
        close();
      } catch (error) {
        status.replaceChildren(formError(error));
        keep.disabled = false;
      }
    });
    body.replaceChildren(editor);
    input.focus();
  }
  show();
  return el('div', { className: 'column' }, el('div', { className: 'name' }, el('code', {}, name)), body);
}

// Reading names takes longer than the text is long (each unclosed `[` is read to the end), so a very long one is left.
const longestNamedSql = 20000;

// Under an answer: the tables its SQL names, each opening in place. `sql` is read again when the person edits it.
// `after` is what follows a saved change.
function usedInAnswer(id, sql, workspace, known, after) {
  const node = el('div', { className: 'used', role: 'group', ariaLabel: 'Used in this answer' });
  const done = el('div', { role: 'status' });
  const saver = find => async (shown, text) => {
    known.doc = await saveMeaning(id, find, shown, text);
    done.replaceChildren(el('p', {}, 'Saved. The next question uses it.'), after());
  };
  const fill = (box, { item, view, all, columns }) => {
    // A view is changed where views are written, not here.
    const table = view ? item : tableIn(known.doc, item);
    if (!table) return box.replaceChildren(el('p', { className: 'muted' }, notStored));
    const row = c => {
      const column = (table.columns ?? []).find(x => x.name === c.name);
      if (!column) return el('p', { className: 'muted' }, el('code', {}, c.name), ': ', notStored);
      return described(c.name, { ...column }, () => (view ? table.origin : column.origin), workspace,
        !view && saver(doc => tableIn(doc, item)?.columns.find(x => x.name === c.name)));
    };
    box.replaceChildren(described(item.name, { ...table }, () => table.origin, workspace, !view && saver(doc => tableIn(doc, item))),
      el('h3', {}, all ? 'All columns' : 'Columns named in this SQL'),
      ...(columns.length ? columns.map(row) : [el('p', { className: 'muted' }, 'No column is named.')]));
  };
  const joinsOf = tables => {
    const inside = end => tables.find(t => end.toLowerCase().startsWith(`${t.item.schema}.${t.item.name}.`.toLowerCase()));
    const short = end => end.split('.').slice(1).join('.');
    const joins = known.doc.joins.filter(j => inside(j.from) && inside(j.to));
    const row = j => {
      const [wrongRow, box] = check('This join is wrong', j.excluded);
      const mark = badge('Not used in questions', 'warn');
      mark.hidden = !j.excluded;
      box.addEventListener('change', async () => {
        box.disabled = true;
        try {
          known.doc = await saveJoin(id, j, box.checked);
          mark.hidden = !box.checked;
          done.replaceChildren(el('p', {}, 'Saved. The next question uses it.'), after());
        } catch (error) {
          box.checked = !box.checked;
          done.replaceChildren(formError(error));
        }
        box.disabled = false;
      });
      return el('li', {}, el('span', { className: 'grow' }, el('code', {}, short(j.from)), ' to ', el('code', {}, short(j.to))),
        badge(joinLabel(j.origin, j.file)), mark, wrongRow);
    };
    return joins.length ? [el('h3', {}, 'Joins'), el('p', { className: 'muted' }, wrongJoinNote), el('ul', { className: 'joins' }, ...joins.map(row))] : [];
  };
  let drawn; // what the list shows now
  const draw = () => {
    const text = sql();
    if (text.length > longestNamedSql) {
      drawn = null;
      node.hidden = false;
      node.replaceChildren(el('p', { className: 'muted' }, 'This SQL is too long to list its names.'));
      return;
    }
    const { tables, gone } = namedInSql(text, known.doc);
    // Typing seldom changes the names, and an open panel stays as it is when they do not change.
    const key = JSON.stringify([tables.map(t => [t.item.schema, t.item.name, t.all, t.columns.map(c => c.name)]), gone]);
    if (key === drawn) return;
    drawn = key;
    const panels = tables.map(() => el('div', { className: 'used-table', hidden: true }));
    const joinBox = el('div', { hidden: true }, ...joinsOf(tables));
    const toggles = tables.map((t, i) => {
      const toggle = button(t.item.name, 'chip', null, async () => {
        const open = panels[i].hidden;
        if (open) {
          // Read again at each opening: another screen or tab may have changed a text.
          try {
            known.doc = (await api('GET', `/workspaces/${id}/knowledge`)).doc;
            fill(panels[i], t);
            joinBox.replaceChildren(...joinsOf(tables));
          } catch (error) {
            panels[i].replaceChildren(formError(error));
          }
        }
        panels[i].hidden = !open;
        toggle.setAttribute('aria-expanded', String(open));
        joinBox.hidden = panels.every(p => p.hidden);
      });
      toggle.setAttribute('aria-expanded', 'false');
      return toggle;
    });
    node.replaceChildren(...[
      toggles.length > 0 && el('div', { className: 'chips' }, el('span', { className: 'muted' }, 'Used:'), ...toggles),
      ...panels, joinBox, done,
      ...gone.map(name => el('p', { className: 'muted' }, el('code', {}, name), ': ', notStored)),
    ].filter(Boolean));
    node.hidden = !tables.length && !gone.length;
  };
  draw();
  return [node, draw];
}

async function ask(view, id) {
  // The saved questions are only examples here: without them the generated ones are shown.
  const savedList = () => api('GET', `/workspaces/${id}/examples`).catch(() => []);
  const own = api('GET', `/workspaces/${id}`);
  const [workspace, past, { doc }, ai, saved, kept] = await Promise.all([own, api('GET', `/workspaces/${id}/conversations`),
    api('GET', `/workspaces/${id}/knowledge`), api('GET', '/ai'), connectionOf(id, own), savedList()]);
  const chosen = ai.models.find(m => m.id === ai.selected);
  // The stored descriptions, as last read: what "Used in this answer" shows.
  const known = { doc };
  const where = whereOf(ai, workspace.settings);
  const { to, name: model } = where.cloud;
  // Opening Chat loads the model, so the first question does not wait for it. Not for a workspace answered elsewhere.
  if (chosen && !where.here) api('POST', '/ai/load').catch(() => {});
  const log = el('div', { id: 'log', ariaLive: 'polite' });
  const empty = el('div', { className: 'welcome' });
  let conversationId = null;
  let replyTo = null;
  let before = ''; // the question that was asked back about
  const question = el('textarea', { rows: 1, required: true, maxLength: 2000, ariaLabel: 'Your question', placeholder: 'Ask a question about your data...' });
  const fit = () => { question.style.height = 'auto'; question.style.height = `${Math.min(question.scrollHeight + 2, 200)}px`; };
  question.addEventListener('input', fit);

  const bubble = text => el('p', { className: 'you' }, text);
  // Without a connection there is nothing to run SQL on.
  const noRun = !workspace.hasConnection;
  const sqlBlock = (answer, after, first, reread, ran) => {
    // A draft that is not run shows the text the check printed, which is what the app would send to a database.
    // Older answers have only the model's own text.
    const shown = answer.checkedSql ?? answer.sql;
    const view = el('pre', {}, highlight(shown));
    const editor = el('textarea', { rows: 6, value: shown, ariaLabel: 'SQL', hidden: true, spellcheck: false });
    const asShown = editor.value; // a text box turns every line end into one kind
    const toggle = button('Edit', 'ghost small', 'edit', () => {
      editor.hidden = !editor.hidden;
      view.hidden = !editor.hidden;
      view.replaceChildren(highlight(editor.value));
      toggle.querySelector('span').textContent = editor.hidden ? 'Edit' : 'Done';
      if (!editor.hidden) editor.focus();
      else reread();
    });
    // "Run this SQL" does not wait for "Done", so the list under the answer follows the typing.
    editor.addEventListener('input', reread);
    const run = button('Run this SQL', 'small', 'play', async () => {
      run.disabled = true;
      const cancel = new AbortController();
      after.replaceChildren(el('p', { className: 'muted' }, el('span', { className: 'spinner' }), 'Checking and running...'),
        button('Cancel', 'small', null, () => cancel.abort()));
      after.style.scrollMarginBottom = `${send.offsetHeight}px`; // keeps Cancel above the fixed question box
      after.scrollIntoView({ block: 'nearest' });
      try {
        const sql = editor.value;
        ran(editor.value !== asShown);
        const result = await api('POST', `/workspaces/${id}/run`, { messageId: answer.messageId, sql }, cancel.signal);
        after.replaceChildren(outcome(result), correct(id, result, first, sql) ?? '');
      } catch (error) {
        after.replaceChildren(cancel.signal.aborted ? el('p', { className: 'muted' }, 'Cancelled.') : formError(error));
        if (cancel.signal.aborted) question.focus();
      } finally {
        run.disabled = false;
      }
    });
    return el('details', { className: 'sql' }, el('summary', {}, 'Show SQL'), view, editor,
      el('div', { className: 'toolbar' }, !noRun && run, toggle, copyButton(() => editor.value)));
  };

  const show = (userText, answer) => {
    const first = !log.childElementCount;
    const asked = replyTo ? `${before} ${userText}` : userText;
    before = asked;
    replyTo = null;
    empty.hidden = true;
    // A free answer, one the AI wrote, is a draft until a person has checked and saved it.
    const free = answer.model !== 'saved';
    // The words under an answer follow the model that wrote it, not the state of today.
    const from = sourceOf(answer.model, where.cloud);
    const [label, tone] = free && answer.status === 'answered' ? ['Draft', 'warn']
      : !free && answer.status === 'not_run' ? ['Not run', 'warn'] : statuses[answer.status] ?? [answer.status, ''];
    // A saved answer that ran says one thing: it is the checked one.
    const checked = !free && answer.status === 'answered';
    const reply = el('div', { className: `answer ${answer.status}` }, !checked && badge(label, tone),
      !free && !checked && ' ', !free && badge('Saved answer', checked ? 'good' : 'accent'));
    if (answer.status === 'clarify') {
      replyTo = answer.messageId;
      reply.append(el('p', { className: 'lead' }, answer.question),
        el('div', { className: 'chips' }, ...answer.options.map(option =>
          button(option, 'chip', null, () => { question.value = option; send.requestSubmit(); }))),
        el('p', { className: 'muted' }, 'Pick one, or type your own answer.'));
    } else {
      const text = answer.explanation || (answer.status === 'cannot_answer' ? 'This cannot be answered from the schema.' : '');
      const lead = text && el('p', { className: 'lead' }, text);
      if (lead) reply.append(lead);
      if (answer.assumptions?.length) {
        // On a saved answer the lines are about the saved query: nothing was assumed.
        reply.append(el('div', { className: 'assumed' }, free && el('strong', {}, 'Assumed'),
          el('ul', {}, ...answer.assumptions.map(a => el('li', {}, a)))));
      }
      if (answer.sql) {
        const after = el('div', {}, outcome(answer), correct(id, answer, first));
        // Saved conversations keep no rows and no refusal reason.
        if (answer.status === 'not_run') {
          after.append(el('p', {}, noRun
            ? 'Not run: this workspace has no database connection.'
            : 'Not run: no database was connected when this was written.', ' Check the SQL, then run it with an account that can only read.'),
            el('p', { className: 'muted' }, 'The row limit is applied when the app runs the SQL. It is not part of this text.'));
        } else if (!answer.columns && !answer.reason) {
          after.append(el('p', { className: 'muted' }, answer.status !== 'answered' ? 'History shows the reason.'
            : noRun ? 'Results are not stored.' : 'Results are not stored. Run the SQL to see them again.'));
        }
        let redraw;
        // "Read from" names the tables of this SQL only, and the answer of a run does not name them: the list under it does.
        const ran = edited => { if (text.startsWith('Read from:')) lead.hidden = edited; };
        const block = sqlBlock(answer, after, first, () => redraw(), ran);
        const editor = block.querySelector('textarea');
        const [used, draw] = usedInAnswer(id, () => editor.value, workspace, known, () => (free
          ? button('Ask again', 'small', null, () => askAgain(asked))
          : el('p', { className: 'muted' }, 'A saved answer does not change. To get a new one, delete it under Saved and ask again.')));
        redraw = draw;
        // Here the SQL is the answer.
        block.open = answer.status === 'not_run';
        reply.append(block, after, used);
        if (free) reply.append(el('p', { className: 'muted' },
          from ? `Written by ${from.model} at ${from.to}. Check the SQL and the numbers before using them.`
            : where.cloud.far ? 'Draft from a small AI on another computer. It is often wrong. Have the SQL checked before you use the numbers.'
            : here('Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers.')));
      } else {
        reply.append(outcome(answer));
      }
      if (free && hard.test(asked)) reply.append(callout('warn',
        'Questions like this are usually answered wrongly here. Ask someone who knows the data.'));
    }
    const used = answer.details;
    if (from && used?.promptTokens != null) {
      reply.append(el('p', { className: 'muted' }, `Sent to ${from.to}, ${from.model}: ${used.promptTokens} tokens in, ${used.outputTokens ?? '?'} out` +
        (used.costMicroUsd != null ? `, cost ${dollars(used.costMicroUsd)}` : '')));
    }
    reply.append(details(answer.details) ?? '');
    const turn = el('article', {}, bubble(userText), reply);
    log.append(turn);
    return turn;
  };

  const status = el('div', { role: 'status' });
  const action = el('button', { className: 'primary send', ariaLabel: 'Ask', title: 'Ask (Enter)' }, icon('send'));
  const source = where.values ? here(`${model} at ${to}. Your question and sample values leave this computer.`)
    : where.here ? here(`${model} at ${to}. Your question leaves this computer.`)
    : chosen ? (where.cloud.far ? `${chosen.name} AI, on another computer` : here(`${chosen.name} AI, on this computer`))
    : away(ai) ? 'AI model not available right now' : ai.engine.state === 'running' ? 'AI not set up' : 'AI engine not running';
  const send = el('form', { className: 'composer' }, status, el('div', { className: 'box' }, question, action),
    el('p', { className: 'muted meta' }, `${source} - Enter to ask, Shift+Enter for a new line`),
    ...[!where.here && (!chosen || ai.engine.state !== 'running')
      && el('p', { className: 'muted meta' }, 'New questions cannot be answered now. Saved questions still work.')].filter(Boolean));
  send.addEventListener('submit', async event => {
    event.preventDefault();
    const text = question.value.trim();
    if (!text || action.disabled) return;
    action.disabled = true;
    status.replaceChildren();
    empty.hidden = true;
    const cancel = new AbortController();
    const [waiting, done] = waitingFor(id, text, bubble, cancel, where.here, where.cloud.far);
    log.append(waiting);
    waiting.style.scrollMarginBottom = `${send.offsetHeight}px`; // keeps Cancel above the fixed question box
    waiting.scrollIntoView({ block: 'end' });
    try {
      const answer = await api('POST', `/workspaces/${id}/ask`,
        { conversationId, question: text, replyTo, ...(where.here ? { notice: where.cloud.notice, cloudModel: where.cloud.model, cloudValues: where.values } : {}) }, cancel.signal);
      conversationId = answer.conversationId;
      question.value = '';
      fit();
      done();
      show(text, answer).scrollIntoView({ block: 'start' });
    } catch (error) {
      done();
      empty.hidden = log.childElementCount > 0;
      const setup = !hosted && ['NO_MODEL', 'ENGINE_NOT_RUNNING'].includes(error.code) && el('p', { className: 'setup-link' }, aiLink(id));
      // The screen no longer says where a question goes: drawing it again does.
      const stale = error.code === 'CLOUD_CHANGED' && el('p', {}, button('Reload', 'small', null, () => route()));
      status.replaceChildren(...[cancel.signal.aborted ? el('p', { className: 'muted' }, 'Cancelled.') : formError(error), setup, stale].filter(Boolean));
      // The Cancel button left the screen with the waiting bubble.
      if (cancel.signal.aborted) question.focus();
    } finally {
      action.disabled = false;
    }
  });
  question.addEventListener('keydown', event => {
    if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); send.requestSubmit(); }
  });

  const pick = el('select', { ariaLabel: 'Conversation' },
    el('option', { value: '' }, 'Earlier chats'), ...past.map(c => el('option', { value: String(c.id) }, c.title)));
  const load = async () => {
    log.replaceChildren();
    status.replaceChildren();
    replyTo = null;
    conversationId = pick.value ? Number(pick.value) : null;
    empty.hidden = !!conversationId;
    // A new chat offers what was saved since the screen was opened.
    if (!conversationId) offer(await savedList());
    else (await api('GET', `/workspaces/${id}/conversations/${conversationId}`)).forEach(m => show(m.userText, m));
  };
  pick.addEventListener('change', load);
  const fresh = button('New chat', 'small', 'plus', () => { pick.value = ''; load(); question.focus(); });

  // The same question in a new chat, so that the wrong SQL is not context for it.
  async function askAgain(text) {
    if (action.disabled) return;
    pick.value = '';
    await load();
    question.value = text;
    fit();
    send.requestSubmit();
  }

  const tables = doc.tables.filter(t => !t.excluded);
  const generated = tables.slice(0, 3).map((t, i) => [`How many rows are in ${t.name}?`, `Show 10 rows from ${t.name}`,
    `What are the newest entries in ${t.name}?`][i]);
  const examples = el('div', { className: 'chips' });
  const checked = el('h3', { hidden: true }, 'Checked questions');
  // Saved questions that still work, newest first; with none, the generated ones.
  const offer = kept => {
    const mine = kept.filter(q => !q.problem).slice(0, 3).map(q => q.question);
    checked.hidden = !mine.length;
    examples.replaceChildren(...(mine.length ? mine : generated).map(text =>
      button(text, 'chip', null, () => { question.value = text; fit(); question.focus(); })));
  };
  offer(kept);
  empty.append(...[el('span', { className: 'mark big' }, icon('chat')), el('h2', {}, `What do you want to know about ${workspace.name}?`),
    workspace.hasConnection
      ? el('p', { className: 'muted' }, 'Saved questions give checked answers. A new question gets a draft that you must check.')
      : workspace.schemaSource
      ? el('p', {}, 'No database is connected. A new question gets SQL as a draft, checked against your schema and not run.')
      : el('p', {}, el('a', { href: `#/w/${id}/connect` }, 'Connect a database'), takesSchemaFile() ? ' or add a schema file before you ask your first question.' : ' before you ask your first question.'),
    notRead(saved),
    !chosen && where.kept && el('p', {}, where.cloud.far ? 'This workspace does not use the cloud, and no AI model is ready. Choose one in AI setup, or allow the cloud in Settings.'
      : here('This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings.'),
      ' ', aiLink(id), ' ', el('a', { href: `#/w/${id}/settings` }, 'Open Settings')),
    !chosen && !where.cloud.on && (away(ai) ? el('p', {}, ai.engine.message)
      : el('p', {}, ai.engine.state === 'running' ? 'No AI model is ready. ' : here(`${ai.engine.message} `), aiLink(id))),
    checked, examples].filter(Boolean));

  view.classList.add('chat');
  if (!past.length) view.append(steps(id, 'ask', { ai: away(ai) || !!chosen || where.here, connect: hasSchema(workspace) }, fromFile(workspace)));
  view.append(el('div', { className: 'chat-head' }, el('h1', {}, 'Chat'), pick, fresh), empty, log, send);
}

// A stored UTC time as `12 Mar 2026` in the user's own time. Month names are spelled out as the server writes them.
const dayOf = utc => {
  const at = new Date(utc);
  return `${at.getDate()} ${'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ')[at.getMonth()]} ${at.getFullYear()}`;
};

async function savedQuestions(view, id) {
  const list = el('div', {});
  const status = el('div', { role: 'status' });
  const entry = q => {
    const remove = button('Delete', 'small', null, async () => {
      if (!confirm(`Delete this saved question?\n\n${q.question}`)) return;
      remove.disabled = true;
      try {
        await api('DELETE', `/workspaces/${id}/examples/${q.id}`);
        status.replaceChildren();
        await refresh();
        main.focus();
      } catch (error) {
        status.replaceChildren(formError(error));
        remove.disabled = false;
      }
    });
    remove.ariaLabel = `Delete saved question: ${q.question}`;
    const day = dayOf(q.createdAt);
    return el('article', { className: 'card entry' },
      el('h2', {}, q.question),
      q.period && el('p', {}, badge(`Works for any ${q.period}`, 'accent')),
      el('p', { className: 'muted' }, q.period ? `Saved ${day}. Only the dates of the ${q.period} change.`
        : `Saved ${day}. Runs the query exactly as saved.`),
      q.problem && callout('warn', `No longer works: ${q.problem}`,
        el('p', {}, 'If you hid this table or column in Your tables, show it again. Else delete this question and ask again.'),
        readAgain(q.problem)),
      el('details', { className: 'sql' }, el('summary', {}, 'Show SQL'), el('pre', {}, highlight(q.sql)),
        q.period && el('p', { className: 'muted' }, '{from}, {to} and {next} are filled with the dates of the period you ask about.')),
      el('div', { className: 'toolbar' }, remove));
  };
  const refresh = async () => {
    const all = await api('GET', `/workspaces/${id}/examples`);
    list.replaceChildren(...(all.length ? all.map(entry) : [el('p', { className: 'empty' }, 'Nothing saved yet.')]));
  };
  const [workspace] = await Promise.all([api('GET', `/workspaces/${id}`), refresh()]);
  view.append(head('Saved', 'Questions you marked correct. They are answered again without the AI. To change one, delete it and ask again in a new chat.'),
    workspace.hasConnection ? '' : el('p', { className: 'callout warn' }, 'Saving works once a database is connected. Until then a saved question gives its SQL, not run.'),
    status, list);
}

// Query history lines, of a workspace or of a deleted one.
function queryList(entries) {
  const verdicts = {
    allowed: ['Ran', 'good'], blocked: ['Blocked', 'bad'], error: ['Error', 'warn'],
    running: ['No result', 'warn'], cancelled: ['Stopped', ''], not_run: ['Checked, not run', ''],
  };
  return entries.length ? el('div', {}, ...entries.map(e => {
      const [label, tone] = verdicts[e.verdict] ?? [e.verdict, ''];
      return el('article', { className: 'card entry' },
        el('div', { className: 'entry-head' }, badge(label, tone), el('time', {}, new Date(e.at).toLocaleString()),
          el('span', { className: 'muted model' }, e.model), copyButton(() => e.sql)),
        e.verdict === 'running' && el('p', {}, 'Still running, or the app stopped before it finished.'),
        e.reason && el('p', {}, e.reason), el('pre', {}, highlight(e.sql)));
  })) : el('p', { className: 'empty' }, 'Nothing has been checked or run yet.');
}

async function history(view, id) {
  const entries = await api('GET', `/workspaces/${id}/audit?take=100`);
  view.append(head('History', 'Every query that was checked or run, newest first.'), queryList(entries));
}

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
let news = null;

// Draws the screen again, so that the picker and the lists are up to date, and says what happened. Admin stays; a
// screen of the workspace that is gone gives way to Workspaces.
async function afterDelete(name) {
  news = `The workspace ${name} was deleted.`;
  if (location.hash === '#/admin' || location.hash === '#/workspaces') return route();
  location.hash = '#/workspaces';
}

function sayNews(view) {
  if (!news) return;
  view.prepend(el('div', { role: 'status' }, callout('good', ...[news].flat().filter(Boolean))));
  news = null;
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

function myPassword() {
  const [currentRow, current] = field('Current password', { type: 'password', required: true, autocomplete: 'current-password' });
  const [nextRow, next] = field('New password (10 characters or more)', { type: 'password', required: true, autocomplete: 'new-password' });
  return card('My password', form('Change', async () => {
    // The answer brings a new sign-in key; the old one has ended.
    const made = await api('POST', '/auth/password', { current: current.value, next: next.value });
    localStorage.setItem('dbsc-key', made.key);
    current.value = next.value = '';
    return 'Password changed. Your other sign-ins have ended.';
  }, currentRow, nextRow));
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

  const reset = el('div', {}, el('h3', {}, 'Give a new password'), form('Give password', async () => {
    const chosen = list.find(a => String(a.id) === person.value);
    const { password } = await api('POST', `/admin/accounts/${chosen.id}/password`);
    person.value = '';
    return shownOnce(chosen.email, password);
  }, personRow));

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
  return card('People who can sign in',
    el('div', { className: 'scroll', tabIndex: 0, role: 'region', ariaLabel: 'People who can sign in' }, el('table', { className: 'people' },
      el('thead', {}, el('tr', {}, ...['Email', 'Since', 'Workspaces', 'State', 'Action'].map(t => el('th', {}, t)))),
      rows)),
    status, el('h3', {}, 'Add a person'), add, reset);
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
  view.append(head('Admin', here('Workspaces and accounts on this computer.')),
    myWorkspaces(mine), deletedWorkspaces(deleted), myPassword());
  if (me.isOwner) view.append(...await Promise.all([people(), serverSettings()]));
}

async function route() {
  const [, page, id, tab] = location.hash.split('?')[0].split('/');
  // A fresh container per route: a slow screen that was left behind cannot draw into the new one.
  const view = el('div', { className: 'page' });
  main.replaceChildren(view);
  unsaved = null;
  shownHash = location.hash;
  const signedOut = page === 'login';
  side.hidden = signedOut;
  document.body.classList.toggle('signed-out', signedOut);
  // Without the key no call can succeed: nothing is asked.
  if (!signedOut && !('dbsc-key' in localStorage)) { location.hash = '#/login'; return; }
  try {
    // The sign-in screen asks for itself.
    if (!signedOut && !modeKnown) await readMode().catch(() => {});
    if (!signedOut) view.append(shortDemoNotice() || '');
    if (signedOut) {
      document.title = 'Sign in - DB Schema Chat';
      return await login(view);
    }
    const inWorkspace = page === 'w' && /^\d+$/.test(id) && Object.hasOwn(tabs, tab);
    const me = await sidebar(inWorkspace ? id : null, inWorkspace ? tab : null, page);
    document.title = `${inWorkspace ? tabs[tab][0] : page === 'admin' ? 'Admin' : 'Workspaces'} - DB Schema Chat`;
    if (inWorkspace) await tabs[tab][2](view, id);
    else if (page !== 'admin') await workspaces(view);
    else if (id === 'deleted' && /^\d+$/.test(tab)) await deletedQueries(view, tab);
    else await admin(view, me);
    sayNews(view);
  } catch (error) {
    view.append(formError(error));
  }
}

// The address of the screen that is drawn: where a person who chooses to stay is put back.
let shownHash = location.hash;
window.addEventListener('hashchange', () => {
  if (unsaved) {
    if (location.hash === shownHash) return;
    // A sign-in that has ended leaves without asking.
    if (location.hash !== '#/login' && !mayLeave()) {
      location.hash = shownHash;
      const picker = side.querySelector('select');
      if (picker) picker.value = shownHash.split('/')[2] ?? '';
      return;
    }
  }
  route();
});
window.addEventListener('beforeunload', event => { if (unsaved?.()) event.preventDefault(); });
// Signing out in another tab removes the key: this tab leaves its screen too.
window.addEventListener('storage', event => { if (event.key === 'dbsc-key' && !event.newValue) location.hash = '#/login'; });
document.querySelector('.skip').addEventListener('click', event => { event.preventDefault(); main.focus(); });
route();
