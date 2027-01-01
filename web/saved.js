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
    // A row that opens; one that stopped working is open already.
    return el('details', { className: 'entry', open: !!q.problem, heading: q.question },
      el('summary', {}, el('span', {}, q.question),
        el('span', {}, q.problem && badge('No longer works', 'warn'), ' ', q.period && badge(`Works for any ${q.period}`, 'accent')),
        el('span', { className: 'muted' }, day)),
      el('div', { className: 'inner' },
        el('p', { className: 'muted' }, q.period ? `Saved ${day}. Only the dates of the ${q.period} change.`
          : `Saved ${day}. Runs the query exactly as saved.`),
        q.problem && callout('warn', `No longer works: ${q.problem}`,
          el('p', {}, 'If you hid this table or column in Your tables, show it again. Else delete this question and ask again.'),
          readAgain(q.problem)),
        el('details', { className: 'sql' }, el('summary', {}, 'Show SQL'), el('pre', {}, highlight(q.sql)),
          q.period && el('p', { className: 'muted' }, '{from}, {to} and {next} are filled with the dates of the period you ask about.')),
        el('div', { className: 'toolbar' }, remove)));
  };
  const refresh = async () => {
    const all = await api('GET', `/workspaces/${id}/examples`);
    list.replaceChildren(all.length ? rows('q-saved', ['Question', 'Works for', 'Saved'], all.map(entry))
      : el('p', { className: 'empty' }, 'Nothing saved yet.'));
  };
  const [workspace] = await Promise.all([api('GET', `/workspaces/${id}`), refresh()]);
  view.append(head(titleRow('Saved', workspace), 'Questions you marked correct. They are answered again without the AI. To change one, delete it and ask again in a new chat.'),
    workspace.hasConnection ? '' : el('p', { className: 'callout warn' }, 'Saving works once a database is connected. Until then a saved question gives its SQL, not run.'),
    status, list);
}

// A dense list with the names of its columns above it, as the list of tables has.
const rows = (kind, names, entries) => beside(el('div', { className: kind },
  el('div', { className: 'rowhead', ariaHidden: 'true' }, ...names.map(name => el('span', {}, name))),
  el('div', { className: 'rowlist' }, ...entries)), entries);

// From 64rem the chosen row's details and SQL stand beside the list, as one table does in Your tables. Narrower, a row
// opens in place.
function beside(list, entries) {
  const inners = entries.map(entry => entry.querySelector('.inner'));
  const picked = el('section', { className: 'card picked', role: 'region', ariaLabel: 'Chosen row' });
  const node = el('div', { className: 'beside' }, list, picked);
  const wide = matchMedia('(min-width: 64rem)');
  // A saved question that stopped working is the one to look at first.
  let at = Math.max(0, entries.findIndex(entry => entry.open));
  const place = () => {
    entries.forEach((entry, i) => {
      entry.firstElementChild.ariaCurrent = wide.matches && i === at ? 'true' : null;
      if (wide.matches) entry.open = false;
      if (!wide.matches || i !== at) entry.append(inners[i]);
    });
    if (!wide.matches) return picked.replaceChildren();
    const sql = inners[at].querySelector('details.sql');
    if (sql) sql.open = true;
    picked.replaceChildren(el('h2', {}, entries[at].heading), inners[at]);
  };
  entries.forEach((entry, i) => entry.firstElementChild.addEventListener('click', event => {
    if (!wide.matches) return;
    event.preventDefault();
    at = i;
    place();
  }));
  // The listener leaves with the screen.
  const changed = () => (node.isConnected ? place() : wide.removeEventListener('change', changed));
  wide.addEventListener('change', changed);
  place();
  return node;
}

// Query history lines, of a workspace or of a deleted one.
function queryList(entries) {
  const verdicts = {
    allowed: ['Ran', 'good'], blocked: ['Blocked', 'bad'], error: ['Error', 'warn'],
    running: ['No result', 'warn'], cancelled: ['Stopped', ''], not_run: ['Checked, not run', ''],
  };
  return entries.length ? rows('q-history', ['Result', 'SQL', 'Written by', 'When'], entries.map(e => {
    const [label, tone] = verdicts[e.verdict] ?? [e.verdict, ''];
    return el('details', { className: 'entry', heading: 'SQL' },
      el('summary', {}, el('span', {}, badge(label, tone)), el('code', {}, e.sql),
        el('span', { className: 'muted' }, e.model), el('time', { className: 'muted' }, new Date(e.at).toLocaleString())),
      el('div', { className: 'inner' },
        e.verdict === 'running' && el('p', {}, 'Still running, or the app stopped before it finished.'),
        e.reason && el('p', {}, e.reason), el('pre', {}, highlight(e.sql)),
        el('div', { className: 'toolbar' }, copyButton(() => e.sql))));
  })) : el('p', { className: 'empty' }, 'Nothing has been run yet.');
}

async function history(view, id) {
  const [entries, workspace] = await Promise.all([api('GET', `/workspaces/${id}/audit?take=100`), api('GET', `/workspaces/${id}`)]);
  view.append(head(titleRow('History', workspace), 'Every query that was checked or run, newest first.'), queryList(entries));
}
