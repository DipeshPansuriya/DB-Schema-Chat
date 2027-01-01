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


// ---- the answer card ----
// answerCard(context, question, answer) returns { turn, details }. It draws one question and its answer and changes
// nothing else on the screen: the chat screen puts `turn` into the conversation and places `details` (the element for
// what stands beside or behind the answer). `question` is the person's text, `answer` what the server gave.
// `context`, made once by ask() in chat.js:
//   id         the workspace number
//   workspace  the workspace as read (hasConnection, schemaSource, settings)
//   cloud      whereOf(ai, settings).cloud: where a question goes
//   known      { doc }: the stored tables; doc is replaced when a description or a join is saved
//   chat       { number, replyTo, before }: the open chat and its reply state; answerCard reads and writes it
//   question   the question box (textarea)
//   send       the question form (requestSubmit(), and its height keeps Cancel in view)
//   askAgain   askAgain(text, tables): the same question in a new chat
//   isFirst    () => true while the chat has no turn: only a first answer can be saved
const youBubble = text => el('p', { className: 'you' }, text);

function answerCard(context, userText, answer) {
  const { id, workspace, cloud, known, chat, question, send, askAgain, isFirst } = context;
  // Without a connection there is nothing to run SQL on.
  const noRun = !workspace.hasConnection;
  const sqlBlock = (answer, after, first, reread, ran, link) => {
    // A draft that is not run shows the text the check printed, which is what the app would send to a database.
    // Older answers have only the model's own text. An answer that ran shows that text, as before.
    const shown = answer.status === 'not_run' ? answer.checkedSql ?? answer.sql : answer.sql;
    const view = el('pre', {}, highlight(shown));
    const editor = el('textarea', { rows: 6, value: shown, ariaLabel: 'SQL', hidden: true, spellcheck: false });
    const asShown = editor.value; // a text box turns every line end into one kind
    // Only the checked text goes to Superset, never what is typed here.
    link.typed(asShown);
    link.put(answer.checkedSql, asShown);
    editor.addEventListener('input', () => link.typed(editor.value));
    const toggle = button('Edit', 'ghost small', 'edit', () => {
      editor.hidden = !editor.hidden;
      view.hidden = !editor.hidden;
      view.replaceChildren(highlight(editor.value));
      toggle.querySelector('span').textContent = editor.hidden ? 'Edit' : 'Done';
      if (!editor.hidden) editor.focus();
      else reread();
    });
    // "Run this SQL" does not wait for "Done", so the list under the answer follows the typing.
    editor.addEventListener('input', reread);
    const run = button('Run this SQL', 'small', 'play', async () => {
      run.disabled = true;
      const cancel = new AbortController();
      after.replaceChildren(el('p', { className: 'muted' }, el('span', { className: 'spinner' }), 'Checking and running...'),
        button('Cancel', 'small', null, () => cancel.abort()));
      after.style.scrollMarginBottom = `${send.offsetHeight}px`; // keeps Cancel above the fixed question box
      after.scrollIntoView({ block: 'nearest' });
      try {
        const sql = editor.value;
        ran(editor.value !== asShown);
        link.put(null, sql);
        const result = await api('POST', `/workspaces/${id}/run`, { messageId: answer.messageId, sql }, cancel.signal);
        after.replaceChildren(outcome(result), correct(id, result, first, sql) ?? '');
        link.put(result.checkedSql, sql);
        after.append(link.node);
      } catch (error) {
        after.replaceChildren(cancel.signal.aborted ? el('p', { className: 'muted' }, 'Cancelled.') : formError(error));
        if (cancel.signal.aborted) question.focus();
      } finally {
        run.disabled = false;
      }
    });
    return el('details', { className: 'sql' }, el('summary', {}, 'Show SQL'), view, editor,
      el('div', { className: 'toolbar' }, !noRun && run, toggle, copyButton(() => editor.value)));
  };

  const chooseTables = (answer, free, asked) => tableChoice({ id, answer, free, question: asked, known, workspace,
    askWith: tables => askAgain(asked, tables) }) ?? '';

    const first = isFirst();
    const { replyTo, before } = chat;
    const asked = replyTo ? `${before} ${userText}` : userText;
    chat.before = asked;
    chat.replyTo = null;
    // A free answer, one the AI wrote, is a draft until a person has checked and saved it.
    const free = answer.model !== 'saved';
    // The words under an answer follow the model that wrote it, not the state of today.
    const from = sourceOf(answer.model, cloud);
    const [label, tone] = free && answer.status === 'answered' ? ['Draft', 'warn']
      : !free && answer.status === 'not_run' ? ['Not run', 'warn'] : statuses[answer.status] ?? [answer.status, ''];
    // A saved answer that ran says one thing: it is the checked one.
    const checked = !free && answer.status === 'answered';
    const reply = el('div', { className: `answer ${answer.status}` }, !checked && badge(label, tone),
      !free && !checked && ' ', !free && badge('Saved answer', checked ? 'good' : 'accent'));
    if (answer.status === 'clarify') {
      chat.replyTo = answer.messageId;
      reply.append(el('p', { className: 'lead' }, answer.question),
        el('div', { className: 'chips' }, ...answer.options.map(option =>
          button(option, 'chip', null, () => { question.value = option; send.requestSubmit(); }))),
        el('p', { className: 'muted' }, 'Pick one, or type your own answer.'));
      reply.append(chooseTables(answer, free, asked));
    } else {
      const text = answer.explanation || (answer.status === 'cannot_answer' ? 'This cannot be answered from the schema.' : '');
      const lead = text && el('p', { className: 'lead' }, text);
      if (lead) reply.append(lead);
      if (answer.assumptions?.length) {
        // On a saved answer the lines are about the saved query: nothing was assumed.
        reply.append(el('div', { className: 'assumed' }, free && el('strong', {}, 'Assumed'),
          el('ul', {}, ...answer.assumptions.map(a => el('li', {}, a)))));
      }
      if (answer.sql) {
        const after = el('div', {}, outcome(answer), correct(id, answer, first));
        // Saved conversations keep no rows and no refusal reason.
        if (answer.status === 'not_run') {
          after.append(el('p', {}, noRun
            ? 'Not run: this workspace has no database connection.'
            : 'Not run: no database was connected when this was written.', ' Check the SQL, then run it with an account that can only read.'),
            el('p', { className: 'muted' }, 'The row limit is applied when the app runs the SQL. It is not part of this text.'));
        } else if (!answer.columns && !answer.reason) {
          after.append(el('p', { className: 'muted' }, answer.status !== 'answered' ? 'History shows the reason.'
            : noRun ? 'Results are not stored.' : 'Results are not stored. Run the SQL to see them again.'));
        }
        let redraw;
        // "Read from" names the tables of this SQL only, and the answer of a run does not name them: the list under it does.
        const ran = edited => { if (text.startsWith('Read from:')) lead.hidden = edited; };
        const link = supersetSlot(workspace.settings);
        const block = sqlBlock(answer, after, first, () => redraw(), ran, link);
        const editor = block.querySelector('textarea');
        const [meaning, redrawMeaning] = sqlMeaning({ answer, sql: () => editor.value, known, workspace }) ?? [];
        const [used, draw] = usedInAnswer(id, () => editor.value, workspace, known, () => (free
          ? button('Ask again', 'small', null, () => askAgain(asked))
          : el('p', { className: 'muted' }, 'A saved answer does not change. To get a new one, delete it under Saved and ask again.')));
        redraw = () => { draw(); redrawMeaning?.(); };
        // Here the SQL is the answer.
        block.open = answer.status === 'not_run';
        const rating = thumbs({ id, conversationId: chat.number, answer, free, card: reply }) ?? '';
        reply.append(meaning ?? '', block, link.node, after, rating, used, chooseTables(answer, free, asked));
        if (free) reply.append(el('p', { className: 'muted' },
          from ? `Written by ${from.model} at ${from.to}. Check the SQL and the numbers before using them.`
            : cloud.far ? 'Draft from a small AI on another computer. It is often wrong. Have the SQL checked before you use the numbers.'
            : here('Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers.')));
      } else {
        reply.append(outcome(answer));
      }
      if (free && hard.test(asked)) reply.append(callout('warn',
        'Questions like this are usually answered wrongly here. Ask someone who knows the data.'));
    }
    const used = answer.details;
    if (from && used?.promptTokens != null) {
      reply.append(el('p', { className: 'muted' }, `Sent to ${from.to}, ${from.model}: ${used.promptTokens} tokens in, ${used.outputTokens ?? '?'} out` +
        (used.costMicroUsd != null ? `, cost ${dollars(used.costMicroUsd)}` : '')));
    }
    reply.append(details(answer.details) ?? '');
    const turn = el('article', {}, youBubble(userText), reply);
    // Empty until the parts of an answer move into it; the chat screen places it.
    const panel = el('div', { className: 'answer-details' });
    return { turn, details: panel };
}
