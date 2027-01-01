// ---- shell ----
// The menu at the left (every place), the bar of a phone (Home, Chat, Your tables, More), the look switches and the three
// steps.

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

const brand = () => el('a', { className: 'brand', href: '#/workspaces', title: 'DB Schema Chat' },
  el('span', { className: 'mark' }, icon('logo')), el('span', { className: 'brand-name' }, 'DB Schema Chat'));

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

// "More" of the screen that is drawn (a phone). It closes on Escape, on a press outside, and with the next screen.
const menuState = { outside: () => {}, key: () => {} };
document.addEventListener('pointerdown', event => menuState.outside(event.target));
document.addEventListener('keydown', event => menuState.key(event));

// ---- menu width ----
// The side menu shows names ('open') or icons only ('rail'): as the person chose, else by the width of the window.
const menuWide = matchMedia('(min-width: 90rem)');
const menuStored = () => {
  const value = localStorage.getItem('dbsc-menu');
  return value === 'open' || value === 'rail' ? value : null;
};
const menuShown = () => menuStored() ?? (menuWide.matches ? 'open' : 'rail');
const menuToggle = button('', 'ghost side-toggle', 'panel', () => {
  localStorage.setItem('dbsc-menu', menuShown() === 'open' ? 'rail' : 'open');
  applyMenu();
});
menuToggle.ariaLabel = 'Menu names';
function applyMenu() {
  const shown = menuShown();
  document.documentElement.dataset.menu = shown;
  menuToggle.setAttribute('aria-expanded', String(shown === 'open'));
  menuToggle.title = shown === 'open' ? 'Show icons only' : 'Show names';
}
menuWide.addEventListener('change', applyMenu);
applyMenu();
// ---- end of menu width ----

// The width of the page beside the menu, asked like a media query: what the "@container page" rules of the style
// sheets see. `query` is '(min-width: 72rem)' or '(max-width: 66rem)'.
function pageQuery(query) {
  const [, bound, rems] = /(min|max)-width: ([\d.]+)rem/.exec(query);
  const holds = () => {
    const limit = Number(rems) * parseFloat(getComputedStyle(document.documentElement).fontSize);
    return bound === 'min' ? main.clientWidth >= limit : main.clientWidth <= limit;
  };
  const watching = new Map();
  return {
    get matches() { return holds(); },
    addEventListener(type, run) {
      let last = holds();
      const observer = new ResizeObserver(() => requestAnimationFrame(() => {
        if (holds() === last) return;
        last = !last;
        run();
      }));
      observer.observe(main);
      watching.set(run, observer);
    },
    removeEventListener(type, run) { watching.get(run)?.disconnect(); },
  };
}

// Where the line about the cloud stands: outside the menu, so that a narrow menu cannot hide it.
const cloudSlot = document.getElementById('cloud');

// ---- cloud height ----
// On a wide window the line holds the top of the page, and it may take two rows: what sticks under it starts under its
// real height. On a phone the line does not stick, and --bar-h stays the one of the style sheet.
new ResizeObserver(() => {
  const style = document.documentElement.style;
  const height = cloudSlot.offsetHeight;
  if (height && matchMedia('(min-width: 52.02rem)').matches) style.setProperty('--bar-h', `${height}px`);
  else style.removeProperty('--bar-h');
}).observe(cloudSlot);
// ---- end of cloud height ----

// `current` marks "More".
function moreMenu(current, ...entries) {
  const panel = el('div', { id: 'more-menu', className: 'menu' }, ...entries);
  const opener = button('More', 'more-button', 'more', () => setOpen(panel.hidden));
  opener.setAttribute('aria-controls', panel.id);
  if (current) opener.setAttribute('aria-current', 'true');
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
  // Twice on the page: in the side menu and under "More" of a phone. One of the two is shown.
  const account = extra => {
    const signout = button('', 'ghost small', 'out', async () => {
      if (!mayLeave()) return;
      editState.unsaved = null;
      // Also when the call fails (the app is stopped): this page keeps no key.
      await api('POST', '/auth/logout').catch(() => {});
      localStorage.removeItem('dbsc-key');
      location.hash = '#/login';
    });
    signout.append(el('span', {}, 'Sign out'));
    signout.title = 'Sign out';
    // Icons only: the address is cut from sight there, and its first letter carries it.
    const letter = el('span', { className: 'email-mark', role: 'img', title: me.email, ariaLabel: me.email }, me.email.slice(0, 1).toUpperCase());
    return el('div', { className: `account${extra}` }, el('span', { className: 'email', title: me.email }, me.email), letter, signout);
  };
  const line = el('p', { className: 'cloudline', role: 'status', hidden: true });
  // Not waited for: the menu is drawn at once, and a screen says for itself when the app does not answer.
  cloudLineState.redraw = () => cloudLine(line, id).catch(() => {});
  cloudLineState.redraw();
  const to = key => (chosen ? `#/w/${chosen}/${key}` : '#/workspaces');
  const home = !id && page !== 'admin' && page !== 'settings';
  const settingsHere = tab === 'settings' || page === 'settings';
  const settingsAt = chosen ? to('settings') : '#/settings';

  // The side menu: every place, one press away.
  const item = (href, title, glyph, current) => Object.assign(place(href, title, glyph, current), { title });
  const of = key => item(to(key), tabs[key][0], tabs[key][1], key === tab);
  const group = (name, ...links) => el('div', { className: 'side-group', role: 'group', ariaLabel: name },
    el('p', { className: 'side-head', ariaHidden: 'true' }, name), ...links);
  const sideNav = el('nav', { className: 'side-nav', ariaLabel: 'Main' },
    el('div', { className: 'side-group' },
      item('#/workspaces', 'Home', 'home', home),
      item(to('ask'), 'Chat', 'chat', tab === 'ask')),
    group('Your data', item(to('review'), 'Your tables', 'schema', tab === 'review'), of('connect'), of('upload')),
    group('Kept', of('saved'), of('history')),
    el('div', { className: 'side-group side-end' },
      of('ai'),
      item(settingsAt, 'Settings', 'settings', settingsHere),
      item('#/admin', 'Admin', 'admin', page === 'admin')));

  // A phone: the places that are not in the bar are under "More".
  const inMore = chosen ? ['upload', 'connect', 'saved', 'history', 'ai', 'settings'] : [];
  const entries = [
    ...inMore.map(key => place(to(key), tabs[key][0], null, key === tab)),
    !chosen && place('#/settings', 'Settings', null, page === 'settings'),
    place('#/admin', 'Admin', null, page === 'admin'),
    account(''),
  ].filter(Boolean);
  cloudSlot.replaceChildren(line);
  side.replaceChildren(el('div', { className: 'side-top' }, brand(), menuToggle), sideNav, account(' side-account'),
    el('nav', { className: 'nav', ariaLabel: 'Main' },
      place('#/workspaces', 'Home', 'home', home),
      place(to('ask'), 'Chat', 'chat', tab === 'ask'),
      place(to('review'), 'Your tables', 'schema', tab === 'review'),
      moreMenu(page === 'admin' || page === 'settings' || inMore.includes(tab), ...entries)));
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

