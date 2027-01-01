// A stored UTC time as `12 Mar 2026` in the user's own time. Month names are spelled out as the server writes them.
const dayOf = utc => {
  const at = new Date(utc);
  return `${at.getDate()} ${'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ')[at.getMonth()]} ${at.getFullYear()}`;
};

// "Show SQL" and the box it opens over the page. The browser opens and closes it: Escape, a press outside, Close.
function sqlBox(question, sql, note) {
  const close = button('Close', 'small', 'close');
  close.autofocus = true;
  const box = el('div', { className: 'sql-pop', popover: 'auto', role: 'dialog', ariaLabel: question },
    el('h2', {}, question), el('pre', {}, highlight(sql)), ...[note].filter(Boolean),
    el('div', { className: 'toolbar' }, copyButton(() => sql), close));
  close.popoverTargetElement = box;
  close.popoverTargetAction = 'hide';
  const opener = button('Show SQL', 'ghost small', null);
  opener.popoverTargetElement = box;
  return [opener, box];
}

async function savedQuestions(view, id) {
  view.classList.add('rest');
  const list = el('div', {});
  const status = el('div', { role: 'status' });
  let workspace;
  const entry = q => {
    const remove = button('Delete', 'ghost small', 'trash', async () => {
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
    const run = !q.problem && button('Run', 'primary small', 'play', () => {
      run.disabled = true;
      runAgain(id, q.question, list);
    });
    if (run) run.ariaLabel = `Run: ${q.question}`;
    const [show, box] = sqlBox(q.question, q.sql, el('div', {}, ...[
      el('p', { className: 'muted' }, q.period ? `Saved ${day}. Only the dates of the ${q.period} change.` : `Saved ${day}. Runs the query exactly as saved.`),
      q.period && el('p', { className: 'muted' }, '{from}, {to} and {next} are filled with the dates of the period you ask about.'),
    ].filter(Boolean)));
    return el('article', { className: `card item${q.problem ? ' warned' : ''}` },
      el('h2', {}, q.question),
      el('p', { className: 'item-meta muted' }, `${workspace.name} · Saved ${day}`,
        ...[q.period && badge(`Works for any ${q.period}`, 'accent'), q.problem && badge('No longer works', 'warn')].filter(Boolean)),
      ...[q.problem && callout('warn', `No longer works: ${q.problem}`,
        el('p', {}, 'If you hid this table or column in Your tables, show it again. Else delete this question and ask again.'),
        readAgain(q.problem))].filter(Boolean),
      el('div', { className: 'item-actions' }, ...[run, show, copyButton(() => q.sql), remove].filter(Boolean)),
      box);
  };
  const refresh = async () => {
    const all = await api('GET', `/workspaces/${id}/examples`);
    // A question that stopped working is the one to look at first.
    all.sort((a, b) => !!b.problem - !!a.problem);
    list.replaceChildren(all.length ? el('div', { className: 'cards' }, ...all.map(entry))
      : el('div', { className: 'card nothing' }, el('p', {}, 'Nothing saved yet.'),
        el('p', {}, el('a', { href: `#/w/${id}/ask` }, 'Ask a question, then mark the answer correct'))));
  };
  workspace = await api('GET', `/workspaces/${id}`);
  await refresh();
  const title = titleRow('Saved', workspace);
  title.append(info('Questions you marked correct. They are answered again without the AI. To change one, delete it and ask again in a new chat.'));
  view.append(head(title),
    workspace.hasConnection ? '' : el('p', { className: 'callout warn' }, 'Saving works once a database is connected. Until then a saved question gives its SQL, not run.'),
    status, list);
}

// Query history lines, of a workspace or of a deleted one.
function queryList(entries) {
  const verdicts = {
    allowed: ['Ran', 'good'], blocked: ['Blocked', 'bad'], error: ['Error', 'warn'],
    running: ['No result', 'warn'], cancelled: ['Stopped', ''], not_run: ['Checked, not run', ''],
  };
  if (!entries.length) return el('div', { className: 'card nothing' }, el('p', {}, 'Nothing has been run yet.'));
  return el('div', { className: 'cards' }, ...entries.map(e => {
    const [label, tone] = verdicts[e.verdict] ?? [e.verdict, ''];
    // The date as on Saved, and the time in the person's own way.
    const when = `${dayOf(e.at)}, ${new Date(e.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`;
    const [show, box] = sqlBox(`${label}, ${when}`, e.sql);
    return el('article', { className: `card item run ${tone}` },
      el('p', { className: 'item-meta' }, badge(label, tone), el('time', { className: 'muted' }, when),
        el('span', { className: 'muted' }, e.model)),
      ...[e.verdict === 'running' && el('p', {}, 'Still running, or the app stopped before it finished.'),
        e.reason && el('p', {}, e.reason)].filter(Boolean),
      el('pre', { className: 'sql-peek' }, highlight(e.sql)),
      el('div', { className: 'item-actions' }, show, copyButton(() => e.sql)),
      box);
  }));
}

async function history(view, id) {
  view.classList.add('rest');
  const [entries, workspace] = await Promise.all([api('GET', `/workspaces/${id}/audit?take=100`), api('GET', `/workspaces/${id}`)]);
  const title = titleRow('History', workspace);
  title.append(info('Every query that was checked or run, newest first.'));
  view.append(head(title), queryList(entries));
}
