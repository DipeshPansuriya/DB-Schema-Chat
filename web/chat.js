async function ask(view, id) {
  // The saved questions are only examples here: without them the generated ones are shown.
  const savedList = () => api('GET', `/workspaces/${id}/examples`).catch(() => []);
  const own = api('GET', `/workspaces/${id}`);
  const [workspace, past, { doc }, ai, saved, kept] = await Promise.all([own, api('GET', `/workspaces/${id}/conversations`),
    api('GET', `/workspaces/${id}/knowledge`), api('GET', '/ai'), connectionOf(id, own), savedList()]);
  const chosen = ai.models.find(m => m.id === ai.selected);
  // The stored descriptions, as last read: what "Used in this answer" shows.
  const known = { doc };
  const where = whereOf(ai, workspace.settings);
  const { to, name: model } = where.cloud;
  // Opening Chat loads the model, so the first question does not wait for it. Not for a workspace answered elsewhere.
  if (chosen && !where.here) api('POST', '/ai/load').catch(() => {});
  const log = el('div', { id: 'log', ariaLive: 'polite' });
  const empty = el('div', { className: 'welcome' });
  let conversationId = null;
  let replyTo = null;
  let before = ''; // the question that was asked back about
  let pickedTables; // the tables the person chose, for the next question only
  let chatChanged; // what follows another chat being open (chats.js)
  const question = el('textarea', { rows: 1, required: true, maxLength: 2000, ariaLabel: 'Your question', placeholder: 'Ask a question about your data...' });
  const fit = () => { question.style.height = 'auto'; question.style.height = `${Math.min(question.scrollHeight + 2, 200)}px`; };
  question.addEventListener('input', fit);

  const bubble = text => el('p', { className: 'you' }, text);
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

  const show = (userText, answer) => {
    const first = !log.childElementCount;
    const asked = replyTo ? `${before} ${userText}` : userText;
    before = asked;
    replyTo = null;
    empty.hidden = true;
    // A free answer, one the AI wrote, is a draft until a person has checked and saved it.
    const free = answer.model !== 'saved';
    // The words under an answer follow the model that wrote it, not the state of today.
    const from = sourceOf(answer.model, where.cloud);
    const [label, tone] = free && answer.status === 'answered' ? ['Draft', 'warn']
      : !free && answer.status === 'not_run' ? ['Not run', 'warn'] : statuses[answer.status] ?? [answer.status, ''];
    // A saved answer that ran says one thing: it is the checked one.
    const checked = !free && answer.status === 'answered';
    const reply = el('div', { className: `answer ${answer.status}` }, !checked && badge(label, tone),
      !free && !checked && ' ', !free && badge('Saved answer', checked ? 'good' : 'accent'));
    if (answer.status === 'clarify') {
      replyTo = answer.messageId;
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
        const rating = thumbs({ id, conversationId, answer, free, card: reply }) ?? '';
        reply.append(meaning ?? '', block, link.node, after, rating, used, chooseTables(answer, free, asked));
        if (free) reply.append(el('p', { className: 'muted' },
          from ? `Written by ${from.model} at ${from.to}. Check the SQL and the numbers before using them.`
            : where.cloud.far ? 'Draft from a small AI on another computer. It is often wrong. Have the SQL checked before you use the numbers.'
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
    const turn = el('article', {}, bubble(userText), reply);
    log.append(turn);
    return turn;
  };

  const status = el('div', { role: 'status' });
  const action = el('button', { className: 'primary send', ariaLabel: 'Ask', title: 'Ask (Enter)' }, icon('send'));
  const source = where.values ? here(`${model} at ${to}. Your question and sample values leave this computer.`)
    : where.here ? here(`${model} at ${to}. Your question leaves this computer.`)
    : chosen ? (where.cloud.far ? `${chosen.name} AI, on another computer` : here(`${chosen.name} AI, on this computer`))
    : away(ai) ? 'AI model not available right now' : ai.engine.state === 'running' ? 'AI not set up' : 'AI engine not running';
  const send = el('form', { className: 'composer' }, status, el('div', { className: 'box' }, question, action),
    el('p', { className: 'muted meta' }, `${source} - Enter to ask, Shift+Enter for a new line`),
    ...[!where.here && (!chosen || ai.engine.state !== 'running')
      && el('p', { className: 'muted meta' }, 'New questions cannot be answered now. Saved questions still work.')].filter(Boolean));
  send.addEventListener('submit', async event => {
    event.preventDefault();
    const text = question.value.trim();
    if (!text || action.disabled) return;
    action.disabled = true;
    status.replaceChildren();
    empty.hidden = true;
    const tables = pickedTables;
    pickedTables = undefined;
    const cancel = new AbortController();
    const [waiting, done] = waitingFor(id, text, bubble, cancel, where.here, where.cloud.far);
    log.append(waiting);
    waiting.style.scrollMarginBottom = `${send.offsetHeight}px`; // keeps Cancel above the fixed question box
    waiting.scrollIntoView({ block: 'end' });
    try {
      const answer = await api('POST', `/workspaces/${id}/ask`,
        { conversationId, question: text, replyTo, ...(tables && { tables }), ...(where.here ? { notice: where.cloud.notice, cloudModel: where.cloud.model, cloudValues: where.values } : {}) }, cancel.signal);
      conversationId = answer.conversationId;
      question.value = '';
      fit();
      done();
      status.replaceChildren();
      show(text, answer).scrollIntoView({ block: 'start' });
      chatChanged?.();
    } catch (error) {
      done();
      empty.hidden = log.childElementCount > 0;
      const setup = !hosted && ['NO_MODEL', 'ENGINE_NOT_RUNNING'].includes(error.code) && el('p', { className: 'setup-link' }, aiLink(id));
      // The screen no longer says where a question goes: drawing it again does.
      const stale = error.code === 'CLOUD_CHANGED' && el('p', {}, button('Reload', 'small', null, () => route()));
      status.replaceChildren(...[cancel.signal.aborted ? el('p', { className: 'muted' }, 'Cancelled.') : formError(error), setup, stale].filter(Boolean));
      // The Cancel button left the screen with the waiting bubble.
      if (cancel.signal.aborted) question.focus();
    } finally {
      action.disabled = false;
    }
  });
  question.addEventListener('keydown', event => {
    if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); send.requestSubmit(); }
  });

  const pick = el('select', { ariaLabel: 'Conversation' },
    el('option', { value: '' }, 'Earlier chats'), ...past.map(c => el('option', { value: String(c.id) }, c.title)));
  const load = async () => {
    log.replaceChildren();
    status.replaceChildren();
    replyTo = null;
    conversationId = pick.value ? Number(pick.value) : null;
    empty.hidden = !!conversationId;
    chatChanged?.();
    // A new chat offers what was saved since the screen was opened.
    if (!conversationId) offer(await savedList());
    else (await api('GET', `/workspaces/${id}/conversations/${conversationId}`)).forEach(m => show(m.userText, m));
  };
  pick.addEventListener('change', load);
  const fresh = button('New chat', 'small', 'plus', () => { pick.value = ''; load(); question.focus(); });

  // The same question in a new chat, so that the wrong SQL is not context for it. `tables`: the ones the person chose.
  async function askAgain(text, tables) {
    if (action.disabled) {
      status.replaceChildren(el('p', { className: 'muted' }, 'Wait for the running question to finish.'));
      return;
    }
    pick.value = '';
    await load();
    question.value = text;
    fit();
    pickedTables = tables;
    send.requestSubmit();
    if (tables) question.focus();
  }

  const tables = doc.tables.filter(t => !t.excluded);
  const generated = tables.slice(0, 3).map((t, i) => [`How many rows are in ${t.name}?`, `Show 10 rows from ${t.name}`,
    `What are the newest entries in ${t.name}?`][i]);
  const examples = el('div', { className: 'chips' });
  const checked = el('h3', { hidden: true }, 'Checked questions');
  // Saved questions that still work, newest first; with none, the generated ones.
  const offer = kept => {
    const mine = kept.filter(q => !q.problem).slice(0, 3).map(q => q.question);
    checked.hidden = !mine.length;
    examples.replaceChildren(...(mine.length ? mine : generated).map(text =>
      button(text, 'chip', null, () => { question.value = text; fit(); question.focus(); })));
    starters({ box: examples, heading: checked, saved: kept, doc: known.doc, workspace,
      pick: text => { question.value = text; fit(); question.focus(); } });
  };
  offer(kept);
  empty.append(...[el('span', { className: 'mark big' }, icon('chat')), el('h2', {}, `What do you want to know about ${workspace.name}?`),
    workspace.hasConnection
      ? el('p', { className: 'muted' }, 'Saved questions give checked answers. A new question gets a draft that you must check.')
      : workspace.schemaSource
      ? el('p', {}, 'No database is connected. A new question gets SQL as a draft, checked against your schema and not run.')
      : el('p', {}, el('a', { href: `#/w/${id}/connect` }, 'Connect a database'), takesSchemaFile() ? ' or add a schema file before you ask your first question.' : ' before you ask your first question.'),
    notRead(saved),
    !chosen && where.kept && el('p', {}, where.cloud.far ? 'This workspace does not use the cloud, and no AI model is ready. Choose one in AI setup, or allow the cloud in Settings.'
      : here('This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings.'),
      ' ', aiLink(id), ' ', el('a', { href: `#/w/${id}/settings` }, 'Open Settings')),
    !chosen && !where.cloud.on && (away(ai) ? el('p', {}, ai.engine.message)
      : el('p', {}, ai.engine.state === 'running' ? 'No AI model is ready. ' : here(`${ai.engine.message} `), aiLink(id))),
    checked, examples].filter(Boolean));

  view.classList.add('chat');
  if (!past.length) view.append(steps(id, 'ask', { ai: away(ai) || !!chosen || where.here, connect: hasSchema(workspace) }, fromFile(workspace)));
  const chatHead = el('div', { className: 'chat-head' }, el('h1', {}, 'Chat'), pick, fresh);
  view.append(chatHead, empty, log, send);
  chatChanged = chatTools({ id, head: chatHead, pick, fresh, past, current: () => conversationId });
}

