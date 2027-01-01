const statuses = {
  answered: ['Answered', 'good'], clarify: ['One question first', 'accent'], cannot_answer: ['Cannot answer', 'warn'],
  blocked: ['Not run', 'bad'], failed: ['Failed', 'bad'], not_run: ['Draft: not run', 'warn'],
};
const numeric = /^(u?int|tinyint|smallint|bigint|numeric|decimal|float|double|real|money|smallmoney|serial|bigserial)/i;

// Display only: six or more zeros at the end of a fraction are left out, so that money and counts stay as they are.
// The exact value stays in the cell's title, and the SQL is untouched.
const LONG_ZEROS = /^(-?\d+)\.(\d*[1-9])?0{6,}$/;
const shorter = value => value.replace(LONG_ZEROS, (_, whole, part) => (part ? `${whole}.${part}` : whole));

// One row and one column holding a number: it is said large, and the table of it goes to Details.
function oneNumber(answer) {
  const value = answer.rows.length === 1 && answer.columns.length === 1 ? answer.rows[0][0] : null;
  return value !== null && !answer.truncated && (numeric.test(answer.columns[0].type ?? '') || /^-?\d+(\.\d+)?$/.test(value));
}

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
  const title = i => answer.titles?.[i] ?? answer.columns[i].name;
  const count = `${answer.rows.length} ${answer.rows.length === 1 ? 'row' : 'rows'}`;
  const figure = el('figure', { className: 'result' },
    el('div', { className: 'scroll', tabIndex: 0, role: 'region', ariaLabel: 'Query result' }, el('table', {},
      el('thead', {}, el('tr', {}, ...answer.columns.map((c, i) => el('th', { className: right[i] ? 'num' : '',
        ...(title(i) === c.name ? {} : { title: c.name }) }, title(i))))),
      el('tbody', {}, ...answer.rows.map(r => el('tr', {}, ...r.map((v, i) => cell('td', i, v))))))));
  // The card says only what changes how the rows are read; the count and the time are in Details (Technical facts).
  const note = answer.truncated ? badge(`Only the first ${answer.rows.length} rows.`, 'warn') : !answer.rows.length && 'No rows.';
  if (note) figure.append(el('figcaption', {}, note));
  figure.rowsSaid = count + (answer.ms ? ` in ${answer.ms} ms` : '');
  resultTools(figure, answer);
  if (oneNumber(answer)) {
    const table = figure.querySelector('.scroll');
    const value = answer.rows[0][0];
    figure.prepend(el('p', { className: 'result-number' }, el('strong', { title: value }, shorter(value)), el('span', {}, title(0))));
    figure.resultsKeep.prepend(table);
  }
  return figure;
}

function outcome(answer) {
  return el('div', {},
    answer.reason && callout('bad', answer.status === 'blocked' ? `Not run: ${answer.reason}` : answer.reason, readAgain(answer.reason)),
    resultTable(answer));
}

// What the model was sent and how long it took, and what `rows(text)` says of the result on the card.
function modelFacts(d) {
  const seconds = ms => `${(ms / 1000).toFixed(1)} s`;
  const facts = !d ? [] : [
    ['Sent to the model', `${d.promptChars.toLocaleString()} characters`],
    [`Tables sent (${d.tableCount})`, d.tables.join(', ')],
    d.promptTokens != null && ['Tokens', `${d.promptTokens} in, ${d.outputTokens ?? '?'} out`],
    ['Model time', `${seconds(d.modelMs)}${d.modelCalls > 1 ? ` in ${d.modelCalls} calls` : ''}`],
    d.promptMs != null && ['Of which', `loading ${seconds(d.loadMs ?? 0)}, reading ${seconds(d.promptMs)}, writing ${seconds(d.outputMs ?? 0)}`],
    d.dbMs != null && ['Database time', seconds(d.dbMs)],
  ].filter(Boolean);
  const name = el('dt', {}, 'Result');
  const said = el('dd', {});
  const node = el('details', { className: 'sql' }, el('summary', {}, 'Technical facts'),
    el('dl', { className: 'facts' }, name, said, ...facts.flatMap(([term, value]) => [el('dt', {}, term), el('dd', {}, value)])));
  node.rows = text => {
    name.hidden = said.hidden = !text;
    said.textContent = text;
    node.hidden = !text && !d;
  };
  node.rows('');
  return node;
}

// The answers saved from this page, by workspace and message: a stored chat does not say which were saved.
const savedHere = new Set();

// "This is correct" saves the question of a shown result; only the first turn of a chat can be saved.
function correct(id, answer, first, sql) {
  if (answer.model === 'saved' || !answer.columns?.length) return null;
  const savedLink = () => el('a', { href: `#/w/${id}/saved` }, 'See saved questions');
  const key = `${id}:${answer.messageId}`;
  if (savedHere.has(key)) return el('p', { className: 'muted' }, 'Saved. ', savedLink());
  if (!first) return el('p', { className: 'muted' }, 'To save a question, ask it in a new chat.');
  const node = form('This is correct', async () => {
    const { replaced } = await api('POST', `/workspaces/${id}/examples`, { messageId: answer.messageId, sql });
    savedHere.add(key);
    return (action, status) => {
      action.textContent = 'Saved';
      const link = savedLink();
      status.replaceChildren(callout('good', replaced ? 'Saved. It replaced an older saved question.'
        : 'Saved. The same question is now answered without the AI.'), link);
      // The button is off now, so the keyboard goes on from the link.
      link.focus();
    };
  });
  // Quiet: the one filled button of the screen is the question box's.
  node.querySelector('button').className = 'ghost';
  return node;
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
  const [waiting] = answerShell('', [el('p', { className: 'muted' }, el('span', { className: 'spinner' }), label), usual,
    el('div', { className: 'skeleton' }), el('div', { className: 'skeleton short' }),
    button('Cancel', 'small', null, () => cancel.abort())]);
  const node = el('article', {}, bubble(text), waiting);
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

// The mark beside an answer and its bubble.
function answerShell(status, children) {
  const bubble = el('div', { className: 'bubble' }, ...children);
  const mark = el('span', { className: 'avatar', ariaHidden: 'true' }, icon('logo'));
  return [el('div', { className: `answer ${status}` }, mark, bubble), bubble];
}

// "Copy SQL": the text as it stands when pressed.
function sqlCopy(text) {
  const node = button('Copy SQL', 'ghost', null, async () => {
    const label = node.querySelector('span');
    try {
      await navigator.clipboard.writeText(text());
      label.textContent = 'Copied';
    } catch {
      label.textContent = 'Copy failed';
    }
    setTimeout(() => { label.textContent = 'Copy SQL'; }, 1500);
  });
  return node;
}

// Said wherever SQL is shown.
const readOnlyAdvice = () => el('p', { className: 'muted small' }, 'Check the SQL, then run it with an account that can only read.');

function answerCard(context, userText, answer) {
  const { id, workspace, cloud, known, chat, question, send, askAgain, isFirst } = context;
  // Without a connection there is nothing to run SQL on.
  const noRun = !workspace.hasConnection;
  const sqlBlock = (answer, first, reread, ran, link, { after, runSlot, results }) => {
    // A draft that is not run shows the text the check printed, which is what the app would send to a database.
    // Older answers have only the model's own text. An answer that ran shows that text, as before.
    const shown = answer.status === 'not_run' ? answer.checkedSql ?? answer.sql : answer.sql;
    const view = el('pre', {}, highlight(shown));
    const editor = el('textarea', { rows: 6, value: shown, ariaLabel: 'SQL', hidden: true, spellcheck: false });
    const asShown = editor.value; // a text box turns every line end into one kind
    // A draft that is not run keeps its SQL on the card too: there the SQL is the answer.
    const onCard = answer.status === 'not_run' ? el('pre', {}, highlight(shown)) : null;
    // Only the checked text goes to Superset, never what is typed here.
    link.typed(asShown);
    link.put(answer.checkedSql, asShown);
    editor.addEventListener('input', () => link.typed(editor.value));
    editor.addEventListener('input', () => onCard?.replaceChildren(highlight(editor.value)));
    // "Run this SQL" does not wait for "Done", so the list under the answer follows the typing.
    editor.addEventListener('input', reread);
    const opening = noRun ? 'Edit' : 'Edit and run';
    const toggle = button(opening, 'ghost', null, () => {
      editor.hidden = !editor.hidden;
      view.hidden = !editor.hidden;
      view.replaceChildren(highlight(editor.value));
      toggle.querySelector('span').textContent = editor.hidden ? opening : 'Done';
      run.hidden = editor.hidden;
      if (!editor.hidden) editor.focus();
      else reread();
    });
    const run = button('Run this SQL', 'small', 'play', () => go(false));
    run.hidden = true;
    const status = el('div', { role: 'status' });
    let running = false;
    // The result is drawn on the card. How the run goes is said there, and in Details when it was started there.
    // `quiet`: the run the screen makes by itself when a chat is opened, which does not move the page. True with rows.
    const go = async (fromCard, quiet, cancel = new AbortController()) => {
      if (running) return false;
      running = true;
      run.disabled = true;
      const both = make => {
        after.replaceChildren(make());
        status.replaceChildren(...(fromCard ? [] : [make()]));
      };
      both(() => el('div', {}, el('p', { className: 'muted' }, el('span', { className: 'spinner' }), 'Checking and running...'),
        button('Cancel', 'small', null, () => cancel.abort())));
      // Rows of an earlier run are not left beside another SQL.
      results(null);
      runSlot.hidden = true;
      (fromCard ? after : status).style.scrollMarginBottom = `${send.offsetHeight}px`; // keeps Cancel above the fixed question box
      if (!quiet) (fromCard ? after : status).scrollIntoView({ block: 'nearest' });
      try {
        const sql = editor.value;
        ran(editor.value !== asShown);
        link.put(null, sql);
        const result = await api('POST', `/workspaces/${id}/run`, { messageId: answer.messageId, sql }, cancel.signal);
        const drawn = outcome(titled(result, sql));
        after.replaceChildren(drawn);
        status.replaceChildren(...(fromCard ? [] : [el('p', { className: 'muted' }, 'The result is on the card.')]));
        results(drawn, result, sql);
        link.put(result.checkedSql, sql);
        // A run of its own that gave no rows leaves the button where it was.
        if (quiet && !result.columns) runSlot.hidden = false;
        return !!result.columns;
      } catch (error) {
        both(() => (cancel.signal.aborted ? el('p', { className: 'muted' }, 'Cancelled.') : formError(error)));
        runSlot.hidden = false;
        if (cancel.signal.aborted && after.isConnected) question.focus();
        return false;
      } finally {
        running = false;
        run.disabled = false;
      }
    };
    const links = el('div', { className: 'links' }, sqlCopy(() => editor.value), toggle, !noRun && run);
    return { node: el('section', { className: 'sql' }, el('details', { className: 'showsql' }, el('summary', {}, 'Show SQL'), view, editor, links,
      readOnlyAdvice(), status)), editor, onCard, go };
  };

  const chooseTables = (answer, free, asked) => tableChoice({ id, answer, free, question: asked, known, workspace,
    askWith: tables => askAgain(asked, tables) });

  // Headings in words for the rows of `result`, which `sql` returned.
  const titled = (result, sql) => {
    if (result.columns) result.titles = columnTitles(result.columns.map(c => c.name), sql, known.doc);
    return result;
  };

  const first = isFirst();
  const { replyTo, before } = chat;
  const asked = replyTo ? `${before} ${userText}` : userText;
  chat.before = asked;
  chat.replyTo = null;
  // A free answer, one the AI wrote, is a draft until a person has checked and saved it.
  const free = answer.model !== 'saved';
  // The words under an answer follow the model that wrote it, not the state of today.
  const from = sourceOf(answer.model, cloud);
  const [label, tone] = free && answer.status === 'answered' ? ['Draft: check before you use the numbers', 'warn']
    : !free && answer.status === 'not_run' ? ['Not run', 'warn'] : statuses[answer.status] ?? [answer.status, ''];
  // A saved answer that ran says one thing: it is the checked one.
  const checked = !free && answer.status === 'answered';
  const [box, reply] = answerShell(answer.status, []);
  // What stands behind the answer; the chat screen places it, and shows nothing when it stays empty.
  const panel = el('div', { className: 'answer-details' });
  // Below the wide window Details is opened from the card: the chat screen listens for this button.
  let rerun; // set where an earlier answer can read its rows again
  const opener = button('Details and SQL', 'ghost', null, () => {
    if (!panel.closest('dialog')) panel.scrollIntoView({ block: 'nearest' });
  });
  opener.dataset.open = 'details';
  opener.ariaHasPopup = 'dialog';
  const facts = modelFacts(answer.details);
  if (answer.status === 'clarify') {
    chat.replyTo = answer.messageId;
    // The question is the mark: no badge over it.
    reply.append(el('p', {}, el('strong', {}, answer.question)),
      el('div', { className: 'chips' }, ...answer.options.map(option =>
        button(option, 'chip', null, () => { question.value = option; send.requestSubmit(); }))),
      el('p', { className: 'muted small' }, 'Pick one, or type your own answer below.'));
    const choice = chooseTables(answer, free, asked);
    if (choice) reply.append(el('div', { className: 'links' }, choice));
  } else {
    if (!checked) reply.append(badge(label, tone));
    if (!free) reply.append(checked ? '' : ' ', badge('Saved answer', checked ? 'good' : 'accent'));
    if (free && hard.test(asked)) reply.append(callout('warn',
      'Questions like this are usually answered wrongly here. Ask someone who knows the data.'));
    const text = answer.explanation || (answer.status === 'cannot_answer' ? 'This cannot be answered from the schema.' : '');
    const lead = text && el('p', { className: 'said' }, text);
    // "Read from" gives way to a sentence made from the checked SQL, where one can be made.
    const shownSql = answer.status === 'not_run' ? answer.checkedSql ?? answer.sql
      : answer.status === 'answered' ? answer.sql : null;
    const plain = shownSql && text.startsWith('Read from:') ? sqlInWords(shownSql, known.doc, true) : '';
    if (plain) lead.textContent = `${plain[0].toUpperCase()}${plain.slice(1)}.`;
    // The result, then the one plain line. "Read from" goes with the result of the answer's own SQL.
    const after = el('div', { className: 'answer-result' }, outcome(titled(answer, answer.sql)));
    reply.append(after);
    if (lead) reply.append(lead);
    // On a saved answer the lines are about the saved query: nothing was assumed.
    const assumed = answer.assumptions?.length ? el('section', {}, el('h3', {}, free ? 'Assumed' : 'About this query'),
      el('ul', {}, ...answer.assumptions.map(a => el('li', {}, a)))) : null;
    if (!answer.sql) {
      if (assumed) panel.append(assumed);
    } else {
      // Where the run button of the card stands, when the card has no rows to show.
      const runSlot = el('div', { className: 'answer-rerun' });
      const tabs = el('span', { className: 'results-tabslot' });
      const keepRows = el('div', { className: 'links' });
      const keep = el('details', { className: 'keep' });
      // The chart tabs go to the card and the buttons for the rows to Details, each time rows are drawn.
      const results = (drawn, result, sql) => {
        const figure = drawn?.querySelector('figure');
        facts.rows(figure?.rowsSaid ?? '');
        tabs.replaceChildren(figure?.resultsTabs ?? '');
        keepRows.replaceChildren(figure?.resultsKeep ?? '', (result && correct(id, result, first, sql)) ?? '');
        keepRows.hidden = !keepRows.textContent;
        keep.hidden = keepRows.hidden;
      };
      results(after, answer);
      let redraw;
      // "Read from" names the tables of this SQL only, and the answer of a run does not name them: the list under it does.
      const ran = edited => { if (text.startsWith('Read from:')) lead.hidden = edited; };
      const link = supersetSlot(workspace.settings);
      const block = sqlBlock(answer, first, () => redraw(), ran, link, { after, runSlot, results });
      const { editor } = block;
      // "Show the result": the one filled action of a card whose rows are not on the screen.
      const showResult = () => button('Show the result', 'primary', 'play', () => block.go(true));
      const [meaning, redrawMeaning] = sqlMeaning({ answer, sql: () => editor.value, known, workspace }) ?? [];
      const [used, draw] = usedInAnswer(id, () => editor.value, workspace, known, () => (free
        ? button('Ask again', 'small', null, () => askAgain(asked))
        : el('p', { className: 'muted' }, 'A saved answer does not change. To get a new one, delete it under Saved and ask again.')));
      redraw = () => { draw(); redrawMeaning?.(); };

      // A draft that is not run: the advice stands right under its SQL.
      if (block.onCard) reply.append(block.onCard, readOnlyAdvice());
      // Saved conversations keep no rows and no refusal reason.
      if (answer.status === 'not_run') {
        reply.append(el('p', { className: 'muted small' }, noRun
          ? 'Not run: this workspace has no database connection.'
          : 'Not run: no database was connected when this was written.'));
        if (!noRun) {
          runSlot.append(showResult());
          reply.append(runSlot);
        }
        reply.append(el('div', { className: 'links' }, sqlCopy(() => editor.value),
          noRun && el('a', { className: 'answer-add', href: `#/w/${id}/connect` }, 'Add my database')));
        block.node.querySelector('.links').after(el('p', { className: 'muted small' }, 'The row limit is applied when the app runs the SQL. It is not part of this text.'));
      } else if (!answer.columns && !answer.reason) {
        if (answer.status === 'answered' && !noRun) {
          runSlot.append(showResult(), info('Results are not stored. Run the SQL to see them again.'));
          rerun = cancel => block.go(true, true, cancel);
        } else {
          runSlot.append(el('p', { className: 'muted small' }, answer.status !== 'answered' ? 'History shows the reason.' : 'Results are not stored.'));
        }
        reply.append(runSlot);
      }

      const choice = chooseTables(answer, free, asked);
      // First and in no fold: beside the conversation it is read without opening anything.
      if (free) panel.append(el('section', {}, el('p', { className: 'muted small' },
        from ? `Written by ${from.model} at ${from.to}. Check the SQL and the numbers before using them.`
          : cloud.far ? 'Draft from a small AI on another computer. It is often wrong. Have the SQL checked before you use the numbers.'
          : here('Draft from a small AI on this computer. It is often wrong. Have the SQL checked before you use the numbers.'))));
      // Words first: what was used, what was assumed, what can be done with it, and the SQL last, folded.
      const about = el('section', {}, el('h3', {}, 'What this answer used'), meaning ?? '', used);
      const elsewhere = el('div', { className: 'links superset-links' }, link.node);
      panel.append(about, assumed ?? '', choice ? el('section', {}, choice) : '', keep, elsewhere, block.node);
      if (assumed && free) {
        const see = button('See what was assumed', 'ghost small answer-assumed', null, () => opener.click());
        reply.append(see);
      }
      keep.append(el('summary', {}, el('h3', {}, 'Keep the result')), keepRows);
      keep.open = true;

      const rating = thumbs({ id, conversationId: chat.number, answer, keep, openKeep: () => { keep.open = true; opener.click(); } });
      reply.append(el('div', { className: 'links' }, tabs, opener, rating));
    }
  }
  if (answer.sql || answer.details) panel.append(el('section', {}, facts));
  if (answer.status !== 'clarify' && !answer.sql && panel.childElementCount) reply.append(el('div', { className: 'links links-open' }, opener));
  const used = answer.details;
  if (from && used?.promptTokens != null) {
    reply.append(el('p', { className: 'muted small' }, `Sent to ${from.to}, ${from.model}: ${used.promptTokens} tokens in, ${used.outputTokens ?? '?'} out` +
      (used.costMicroUsd != null ? `, cost ${dollars(used.costMicroUsd)}` : '')));
  }
  const turn = el('article', {}, youBubble(userText), box);
  return { turn, details: panel, rerun };
}
