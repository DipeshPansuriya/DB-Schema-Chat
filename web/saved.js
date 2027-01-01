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

