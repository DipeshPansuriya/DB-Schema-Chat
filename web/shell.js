// ---- shell ----
// The top bar (Home, Chat, Your tables, More), its bottom form on a phone, the look switches and the three steps.

// A choice of the look: theme.js applies it before the first paint. '' is the default, and then nothing is stored.
function lookSwitch(label, attr, choices, store) {
  const root = document.documentElement;
  const buttons = choices.map(([value, text]) => {
    const node = button(text, '', null, () => {
      if (value) root.dataset[attr] = value;
      else delete root.dataset[attr];
      store(value);
      mark();
    });
    node.dataset.value = value;
    return node;
  });
  const mark = () => buttons.forEach(b => b.setAttribute('aria-pressed', String(b.dataset.value === (root.dataset[attr] ?? ''))));
  mark();
  return el('div', { className: 'segmented', role: 'group', ariaLabel: label }, ...buttons);
}

const themeSwitch = () => lookSwitch('Theme', 'theme', [['', 'Auto'], ['light', 'Light'], ['dark', 'Dark']],
  value => (value ? localStorage.setItem('dbsc-theme', value) : localStorage.removeItem('dbsc-theme')));
const styleSwitch = () => lookSwitch('Style', 'style', [['', 'Calm'], ['friendly', 'Friendly']],
  value => (value ? localStorage.setItem('dbsc-style', value) : localStorage.removeItem('dbsc-style')));

// In Settings, and alone on #/settings for a person with no workspace.
const appearanceCard = () => card('Appearance',
  el('div', { className: 'look' }, el('span', {}, 'Style'), styleSwitch(), el('span', {}, 'Theme'), themeSwitch()));

const brand = () => el('a', { className: 'brand', href: '#/workspaces' }, el('span', { className: 'mark' }, icon('logo')), 'DB Schema Chat');

const tabs = {
  ask: ['Chat', 'chat', ask], review: ['Your tables', 'schema', review], upload: ['Files', 'upload', upload],
  connect: ['Database', 'plug', connect], history: ['History', 'history', history], settings: ['Settings', 'settings', settings],
  ai: ['AI setup', 'chip', aiSetup], saved: ['Saved', 'check', savedQuestions],
};

// A link of the bar or of "More"; `current` marks the screen that is shown.
function place(href, title, glyph, current) {
  const link = el('a', { href }, glyph && icon(glyph), el('span', {}, title));
  if (current) link.setAttribute('aria-current', 'page');
  return link;
}

// "More" of the screen that is drawn. It closes on Escape, on a press outside, and with the next screen.
const menuState = { outside: () => {}, key: () => {}, width: () => {} };
document.addEventListener('pointerdown', event => menuState.outside(event.target));
document.addEventListener('keydown', event => menuState.key(event));
// From this width the bar has room for Database, Saved and History; below it they are under "More".
const wideBar = matchMedia('(min-width: 80rem)');
wideBar.addEventListener('change', () => menuState.width());

// `current` marks "More"; `currentNarrow` marks it only while the bar is narrow.
function moreMenu(current, currentNarrow, ...entries) {
  const panel = el('div', { id: 'more-menu', className: 'menu' }, ...entries);
  const opener = button('More', 'more-button', 'more', () => setOpen(panel.hidden));
  opener.setAttribute('aria-controls', panel.id);
  menuState.width = () => {
    if (current && !(currentNarrow && wideBar.matches)) opener.setAttribute('aria-current', 'true');
    else opener.removeAttribute('aria-current');
  };
  menuState.width();
  const box = el('div', { className: 'more' }, opener, panel);
  const setOpen = open => {
    panel.hidden = !open;
    opener.setAttribute('aria-expanded', String(open));
  };
  setOpen(false);
  menuState.outside = target => { if (!box.contains(target)) setOpen(false); };
  menuState.key = event => {
    if (event.key !== 'Escape' || panel.hidden) return;
    setOpen(false);
    opener.focus();
  };
  // Tabbing past the last entry closes it too.
  box.addEventListener('focusout', event => { if (event.relatedTarget && !box.contains(event.relatedTarget)) setOpen(false); });
  // Also a link to the screen that is already shown.
  panel.addEventListener('click', event => { if (event.target.closest('a')) setOpen(false); });
  return box;
}

// The workspace of a screen, named under its title. To switch, the link goes to Home.
const workspaceLine = workspace => el('p', { className: 'small muted' }, 'Workspace: ', el('a', { href: '#/workspaces' }, workspace.name), ' (change)');
// A title with that line beside it; head() takes it in place of the words.
const titleRow = (title, workspace) => el('div', { className: 'title' }, el('h1', {}, title), workspaceLine(workspace));

// `id` and `tab` are those of the address, null outside a workspace; `page` is its first part.
async function topBar(id, tab, page) {
  // One after the other: a sign-in that has ended is found by the first call alone.
  const me = await api('GET', '/auth/me');
  ownerState.here = me.isOwner === true;
  const list = await api('GET', '/workspaces');
  // Chat and Your tables need a workspace (barWorkspace in guide.js).
  if (id && list.some(w => String(w.id) === id)) localStorage.setItem('dbsc-workspace', String(Number(id)));
  const last = localStorage.getItem('dbsc-workspace');
  // With several and none visited, which of them is ready is worked out as on Home.
  if (!id && list.length > 1 && !list.some(w => String(w.id) === last)) {
    await Promise.all(list.filter(w => w.hasConnection)
      .map(async w => { w.unread = (await connectionOf(w.id, w).catch(() => null))?.schemaRead === false; }));
  }
  const chosen = barWorkspace(list, id, last, hosted);
  const signout = button('Sign out', 'ghost small', null, async () => {
    if (!mayLeave()) return;
    editState.unsaved = null;
    // Also when the call fails (the app is stopped): this page keeps no key.
    await api('POST', '/auth/logout').catch(() => {});
    localStorage.removeItem('dbsc-key');
    location.hash = '#/login';
  });
  const line = el('p', { className: 'cloudline', role: 'status', hidden: true });
  // Not waited for: the bar is drawn at once, and a screen says for itself when the app does not answer.
  cloudLineState.redraw = () => cloudLine(line, id).catch(() => {});
  cloudLineState.redraw();
  const to = key => (chosen ? `#/w/${chosen}/${key}` : '#/workspaces');
  const inMore = chosen ? ['upload', 'connect', 'saved', 'history', 'ai', 'settings'] : [];
  // On a wide window these stand in the bar (shell.css), and "More" keeps the rest.
  const inBar = ['connect', 'saved', 'history'];
  const bar = inBar.map(key => {
    const link = place(to(key), tabs[key][0], tabs[key][1], key === tab);
    link.className = 'wide-only';
    return link;
  });
  const entries = [
    ...inMore.map(key => Object.assign(place(`#/w/${chosen}/${key}`, tabs[key][0], null, key === tab),
      inBar.includes(key) ? { className: 'narrow-only' } : {})),
    !chosen && place('#/settings', 'Settings', null, page === 'settings'),
    place('#/admin', 'Admin', null, page === 'admin'),
    el('div', { className: 'account' }, el('span', { className: 'email', title: me.email }, me.email), signout),
  ].filter(Boolean);
  const home = !id && page !== 'admin' && page !== 'settings';
  side.replaceChildren(brand(),
    el('nav', { className: 'nav', ariaLabel: 'Main' },
      place('#/workspaces', 'Home', 'home', home),
      place(to('ask'), 'Chat', 'chat', tab === 'ask'),
      place(to('review'), 'Your tables', 'schema', tab === 'review'),
      ...bar,
      moreMenu(page === 'admin' || page === 'settings' || inMore.includes(tab), inBar.includes(tab), ...entries)),
    line);
  return me;
}

const fromFile = workspace => !workspace.hasConnection && workspace.schemaSource === 'file';
// Ready to ask: a connection, or a stored schema to write SQL from.
const hasSchema = workspace => workspace.hasConnection || !!workspace.schemaSource;

// The three steps to a first answer, the same on Home and in an empty first chat: title, hint, screen.
const STEPS = [
  ['Add your database', 'Or try the sample shop.', 'connect'],
  ['Check your tables', 'Fix any wrong description.', 'review'],
  ['Ask a question', 'Like you would ask a colleague.', 'ask'],
];

// `hrefs`: where each step goes, null for nowhere. `current`: 0 to 2, or -1. `done`: three truths.
function stepList(hrefs, current, done) {
  return el('ol', { className: 'steps', ariaLabel: 'Three steps to your first answer' }, ...STEPS.map(([title, hint], i) => {
    const parts = [el('span', { className: 'dot' }, done[i] && i !== current ? icon('check') : String(i + 1)),
      el('strong', {}, title), !(hosted && i === 0) && el('span', { className: 'muted' }, hint)].filter(Boolean);
    const node = hrefs[i] ? el('a', { href: hrefs[i] }, ...parts) : el('span', {}, ...parts);
    if (i === current) node.setAttribute('aria-current', 'step');
    return el('li', { className: done[i] ? 'done' : '' }, node);
  }));
}

// In an empty chat of a first time. Adding files belongs to the step of checking the tables.
function steps(id, current, done) {
  const at = { ai: 0, connect: 0, upload: 1, review: 1, ask: 2 };
  return stepList(STEPS.map(step => `#/w/${id}/${step[2]}`), ...stepAt(at[current] ?? -1, done));
}

// ---- step at ----
// The step marked as current, and the ones ticked. Without tables it is the first, and no later one counts as done.
function stepAt(current, done) {
  const tables = !!done.connect;
  return [tables ? current : 0, [tables, tables && !!done.review, tables && !!done.ask]];
}
// ---- end of step at ----

