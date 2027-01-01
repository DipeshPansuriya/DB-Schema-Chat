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
  ownerState.here = me.isOwner === true;
  const list = await api('GET', '/workspaces');
  const picker = el('select', { ariaLabel: 'Workspace' },
    el('option', { value: '' }, 'All workspaces'), ...list.map(w => el('option', { value: String(w.id) }, w.name)));
  picker.value = id ?? '';
  picker.addEventListener('change', () => { location.hash = picker.value ? `#/w/${picker.value}/${tab ?? 'ask'}` : '#/workspaces'; });
  const signout = button('Sign out', 'ghost small', 'out', async () => {
    if (!mayLeave()) return;
    editState.unsaved = null;
    // Also when the call fails (the app is stopped): this page keeps no key.
    await api('POST', '/auth/logout').catch(() => {});
    localStorage.removeItem('dbsc-key');
    location.hash = '#/login';
  });
  const adminLink = el('a', { href: '#/admin' }, icon('admin'), el('span', {}, 'Admin'));
  if (page === 'admin') adminLink.setAttribute('aria-current', 'page');
  const line = el('p', { className: 'cloudline', role: 'status', hidden: true });
  // Not waited for: the side bar is drawn at once, and a screen says for itself when the app does not answer.
  cloudLineState.redraw = () => cloudLine(line, id).catch(() => {});
  cloudLineState.redraw();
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

