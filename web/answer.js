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
  const figure = el('figure', { className: 'result' },
    el('div', { className: 'scroll', tabIndex: 0, role: 'region', ariaLabel: 'Query result' }, el('table', {},
      el('thead', {}, el('tr', {}, ...answer.columns.map((c, i) => cell('th', i, c.name)))),
      el('tbody', {}, ...answer.rows.map(r => el('tr', {}, ...r.map((v, i) => cell('td', i, v))))))),
    el('figcaption', {}, count + (answer.ms ? ` in ${answer.ms} ms` : ''),
      answer.truncated && badge(`Cut at ${answer.rows.length} rows.`, 'warn')));
  resultTools(figure, answer);
  return figure;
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

