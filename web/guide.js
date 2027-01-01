// First steps and the sample: workspaces() in workspaces.js calls firstSteps(); what it returns goes above the list.

// ---- time in words ----
// How long ago a time from the server was, as a person says it; '' for none.
function timeWords(at, now) {
  const then = new Date(at || NaN);
  if (Number.isNaN(then.getTime())) return '';
  const minutes = Math.floor((now - then) / 60000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${minutes} ${minutes === 1 ? 'minute' : 'minutes'} ago`;
  // Calendar days, so that last night is "Yesterday" in the morning.
  const day = d => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86400000;
  const days = day(now) - day(then);
  if (days === 0) {
    const hours = Math.floor(minutes / 60);
    return `${hours} ${hours === 1 ? 'hour' : 'hours'} ago`;
  }
  if (days === 1) return 'Yesterday';
  if (days < 7) return `${days} days ago`;
  if (days < 14) return 'Last week';
  return then.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
}
// ---- end of time in words ----

// ---- first steps state ----
// Read from what the app holds now; nothing of it is stored.
// `ready`: the ones that can be asked. `open`: the one of them to ask in; else `next`: the one that still needs its database. `last`: the one visited last.
function homeState(list, last, demo) {
  const ready = list.filter(w => hasSchema(w) && !w.unread);
  const open = (demo && ready.find(w => w.name === 'Shop demo')) || ready.find(w => String(w.id) === last)
    || ready.find(w => w.hasConnection) || ready[0];
  return { open, next: open ? undefined : list.find(w => w.unread) ?? list[0], ready };
}

// The workspace the Chat and Your tables links take: the one in the address, else the last visited, else the one
// Home's button picks (the only one, when there is only one); null with no workspace.
function barWorkspace(list, id, last, demo) {
  if (id) return id;
  const { open, next } = homeState(list, last, demo);
  const workspace = list.find(w => String(w.id) === last) ?? open ?? next;
  return workspace ? String(workspace.id) : null;
}

// The chats (newest number first) and the saved questions that still work, of every workspace that has tables. One
// request at a time: the server limits how many saved lists a person reads at once. One that fails is empty.
async function guideRead(list, get) {
  const recent = [];
  const saved = [];
  for (const workspace of list.filter(hasSchema)) {
    const read = what => get(`/workspaces/${workspace.id}/${what}`).catch(() => []);
    for (const c of await read('conversations')) recent.push({ ...c, workspace });
    for (const q of await read('examples')) if (!q.problem) saved.push({ ...q, workspace });
  }
  recent.sort((a, b) => b.id - a.id);
  saved.sort((a, b) => String(b.createdAt).localeCompare(String(a.createdAt)));
  return { recent, saved };
}
// ---- end of first steps state ----

// One press makes the sample workspace and opens its Chat. `status` says why it could not.
function guideSample(kind, status) {
  const make = button('Try the sample shop', kind, null, async () => {
    make.disabled = true;
    status.replaceChildren();
    try {
      const { id } = await api('POST', '/workspaces/sample');
      location.hash = `#/w/${id}/ask`;
    } catch (error) {
      status.replaceChildren(formError(error));
      make.disabled = false;
    }
  });
  return make;
}

// ---- where a press goes ----
// Read at the press: what was read when Home was drawn may have been changed since, in another tab.
async function whereNow(id) {
  const [ai, workspace] = await Promise.all([api('GET', '/ai'), api('GET', `/workspaces/${id}`)]);
  const where = whereOf(ai, workspace.settings);
  return { line: whereLine(ai, where), stays: !where.here && !where.cloud.far };
}

// "Run again" sends by itself only when the AI is on this computer. Otherwise the question waits in Chat, where the
// line about what leaves is on screen and the person presses Ask. `screen`: nothing happens once it has been left.
async function runAgain(id, question, screen) {
  const now = await whereNow(id).catch(() => null);
  if (screen.isConnected) askInChat(id, question, now?.stays === true);
}

// The ask box and the tiles send only when the line that was on screen at the press still holds. `shown`: that line,
// '' when there was none yet.
async function askFromHome(id, question, shown, screen) {
  const now = await whereNow(id).catch(() => null);
  if (screen.isConnected) askInChat(id, question, shown !== '' && now?.line === shown);
}
// ---- end of where a press goes ----

// The main thing on Home: one box that asks the chosen workspace, and questions to start with. `ready`: the workspaces
// that can be asked; `open`: the one chosen at first. `read`: what guideRead() gives, for the saved questions.
function askBox(ready, open, read) {
  let chosen = open;
  let sent = false;
  // A second press while the screen is leaving sends nothing more.
  const once = run => {
    if (sent) return;
    sent = true;
    run();
  };
  const input = el('input', { type: 'text', maxLength: 2000, autocomplete: 'off', enterKeyHint: 'send', placeholder: 'Type a question, then press Enter' });
  input.setAttribute('aria-labelledby', 'h-ask');
  const where = ready.length > 1 && el('select', { ariaLabel: 'Workspace to ask' }, ...ready.map(w => el('option', { value: w.id }, w.name)));
  if (where) where.value = String(open.id);
  const send = el('button', { type: 'submit', className: 'primary' }, icon('send'), el('span', {}, 'Ask'));
  const asking = el('form', { className: 'askform' }, where || el('span', { className: 'where', title: open.name }, open.name), input, send);
  // Where the question goes is said before the press. Until it is known, or when it has changed since, a press only
  // takes the words to Chat.
  const goes = el('p', { className: 'muted small', role: 'status' });
  let told = false;
  const sayWhere = async open => {
    [told, goes.textContent] = [false, ''];
    const [ai, workspace] = await Promise.all([api('GET', '/ai'), api('GET', `/workspaces/${open.id}`)]);
    if (open !== chosen) return;
    goes.textContent = whereLine(ai, whereOf(ai, workspace.settings));
    told = true;
  };
  asking.addEventListener('submit', event => {
    event.preventDefault();
    const words = input.value.trim();
    if (!words) return input.focus();
    once(() => askFromHome(chosen.id, words, told ? goes.textContent : '', asking));
  });
  const note = el('p', { className: 'muted small', hidden: !fromFile(open) }, 'Tables from a file: you get the SQL, not the numbers.');
  const tiles = el('div', { className: 'asks', role: 'group', ariaLabel: 'Questions to start with' });
  // Checked questions first, then ones made from the tables, as in an empty chat. What cannot be read is left out.
  const showStarters = async open => {
    tiles.replaceChildren();
    const { saved } = await read;
    const { doc } = await api('GET', `/workspaces/${open.id}/knowledge`);
    // Another workspace was chosen meanwhile.
    if (open !== chosen) return;
    const mine = saved.filter(q => q.workspace.id === open.id).map(q => q.question);
    const texts = [...new Set([...mine, ...starterMade(doc)])].slice(0, 4);
    tiles.replaceChildren(...texts.map(text => button(text, 'chip', 'chat', () => once(() => askFromHome(open.id, text, told ? goes.textContent : '', tiles)))));
  };
  sayWhere(open).catch(() => {});
  showStarters(open).catch(() => {});
  if (where) where.addEventListener('change', () => {
    chosen = ready.find(w => String(w.id) === where.value);
    note.hidden = !fromFile(chosen);
    sayWhere(chosen).catch(() => {});
    showStarters(chosen).catch(() => {});
  });
  const box = el('section', { className: 'askbox' }, homeTitle(), asking, goes, note, tiles);
  box.setAttribute('aria-labelledby', 'h-ask');
  return box;
}

const homeTitle = () => el('div', { className: 'hero' }, el('h1', { id: 'h-ask' }, 'Ask your data a question'),
  info('Type it in plain words. You get the answer, and you can see how it was worked out.'));

// The top of Home: the ask box once a workspace is ready; until then the three steps and the next one. `own` is the
// "Add my own database" button, which workspaces() gives its form.
function firstSteps({ list, own, read }) {
  const { open, next, ready } = homeState(list, localStorage.getItem('dbsc-workspace'), hosted);
  if (open) return askBox(ready, open, read);
  const status = el('div', { role: 'status' });
  const steps = stepList([null, null, null], 0, [false, false, false]);
  const block = (...parts) => el('section', { className: 'askbox' }, homeTitle(), steps, ...parts, status);
  if (!list.length) {
    // A demo makes no sample, so the person's own database is the one step.
    own.className = hosted ? 'primary big' : 'big';
    return block(el('div', { className: 'start' }, hosted ? null : guideSample('primary big', status), own),
      !hosted && el('p', { className: 'muted small' }, 'The sample shop has made-up tables and no rows, so you see the SQL but no numbers.'));
  }
  own.className = '';
  return block(el('div', { className: 'nextline' },
    el('p', {}, el('strong', {}, next.unread ? 'Next: read your tables.' : 'Next: add your database.'), ' ',
      el('span', { className: 'muted small' }, next.name)),
    el('a', { className: 'btn primary', href: `#/w/${next.id}/connect` }, next.unread ? 'Read the tables' : 'Add the database'),
    hosted ? null : guideSample('', status), own));
}
