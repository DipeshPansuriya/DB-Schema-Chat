'use strict';
// All database and model text goes in through textContent (createTextNode), never innerHTML.
const main = document.getElementById('view');
const side = document.getElementById('side'); // the top bar

// Public mode, as the app says: the app runs on a server and is a demo.
let hosted = false;
let modeKnown = false;
// A server takes a schema file from its owner alone.
const ownerState = { here: false };
const takesSchemaFile = () => !hosted || ownerState.here;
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
  home: 'M4 11l8-7 8 7M6 10v10h12V10',
  chat: 'M4 5h16v11H9l-5 4z',
  more: 'M5 12h.01M12 12h.01M19 12h.01',
  schema: 'M4 5h16v14H4zM4 10h16M10 10v9',
  plug: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4',
  upload: 'M12 16V4M7 9l5-5 5 5M5 16v3a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-3',
  history: 'M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2',
  settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5',
  logo: 'M5 6c0-1.7 3-3 7-3s7 1.3 7 3-3 3-7 3-7-1.3-7-3zM5 6v12c0 1.7 3 3 7 3s7-1.3 7-3V6M5 12c0 1.7 3 3 7 3s7-1.3 7-3',
  copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
  edit: 'M4 20l1-4L16 5l3 3L8 19z',
  pin: 'M9 4h6l-1 6 3 3H7l3-3zM12 13v7',
  up: 'M7 11v9H4v-9zM7 11l4-7c2 0 2 2 1.5 3L12 10h7c1 0 1.5 1 1.2 2l-2 6.5c-.3 1-1 1.5-2 1.5H7',
  down: 'M7 13V4H4v9zM7 13l4 7c2 0 2-2 1.5-3L12 14h7c1 0 1.5-1 1.2-2l-2-6.5C17.9 4.5 17.2 4 16.2 4H7',
  close: 'M6 6l12 12M18 6L6 18',
  trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13',
  search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5',
  chevron: 'M9 6l6 6-6 6',
  download: 'M12 4v11M7 10l5 5 5-5M5 20h14',
  chart: 'M4 20V4M4 20h16M8 20v-7M13 20V8M18 20v-10',
  panel: 'M4 5h16v14H4zM14 5v14',
  external: 'M14 4h6v6M20 4l-9 9M18 13v7H4V6h7',
  info: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v6M12 7.5v.1',
  play: 'M7 5l12 7-12 7z',
  send: 'M12 19V5M6 11l6-6 6 6',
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
  // The request stays under /api of this app. %2e is a dot to the browser.
  if (!/^(?!.*(?:\.\.|\/\/|%2e))\/[^\\#@\x00-\x20\x7f]*$/i.test(path)) throw new Error('Request failed.');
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
  el('div', {}, title.nodeType ? title : el('h1', {}, title), lead && el('p', { className: 'muted' }, lead)), ...actions);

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

