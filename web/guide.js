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
// `open`: the ready workspace to ask in; else `next`: the one that still needs its database. `last`: the one visited last.
function homeState(list, last, demo) {
  const ready = list.filter(w => hasSchema(w) && !w.unread);
  const open = (demo && ready.find(w => w.name === 'Shop demo')) || ready.find(w => String(w.id) === last)
    || ready.find(w => w.hasConnection) || ready[0];
  return { open, next: open ? undefined : list.find(w => w.unread) ?? list[0] };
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

// The top of Home: the three steps while no workspace is ready, and one line with the one filled button once there is a
// workspace. `own` is the "Add my own database" button, which workspaces() gives its form.
function firstSteps({ list, own }) {
  const { open, next } = homeState(list, localStorage.getItem('dbsc-workspace'), hosted);
  const status = el('div', { role: 'status' });
  const steps = !open && stepList([null, null, null], 0, [false, false, false]);
  const go = (text, href) => el('a', { className: 'btn primary', href }, text);
  if (!list.length) {
    // A demo makes no sample, so the person's own database is the one step.
    own.className = hosted ? 'primary big' : 'big';
    return el('div', {}, steps,
      el('div', { className: 'start' }, hosted ? null : guideSample('primary big', status), own,
        !hosted && el('p', { className: 'muted small' }, 'The sample shop has made-up tables and no rows, so you see the SQL but no numbers.')),
      status);
  }
  own.className = 'ghost';
  const line = open
    ? [el('p', {}, el('strong', {}, 'All set: ask a question.'), ' ',
      el('span', { className: 'muted small' }, open.hasConnection ? 'Database added, tables read.' : 'Tables added from a file.')),
    go(`Ask a question in ${open.name}`, `#/w/${open.id}/ask`)]
    : [el('p', {}, el('strong', {}, next.unread ? 'Next: read your tables.' : 'Next: add your database.'), ' ',
      el('span', { className: 'muted small' }, next.name)),
    go(next.unread ? 'Read the tables' : 'Add the database', `#/w/${next.id}/connect`)];
  return el('div', {}, steps, el('div', { className: 'allset' }, ...line, hosted ? null : guideSample('ghost', status), own), status);
}
