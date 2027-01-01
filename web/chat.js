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
  // The open chat: its number, the message a reply answers, and the question that was asked back about.
  const chat = { number: null, replyTo: null, before: '' };
  let pickedTables; // the tables the person chose, for the next question only
  let chatChanged; // what follows another chat being open (chats.js)
  const question = el('textarea', { rows: 1, required: true, maxLength: 2000, ariaLabel: 'Your question', placeholder: 'Ask a question about your data...' });
  const fit = () => { question.style.height = 'auto'; question.style.height = `${Math.min(question.scrollHeight + 2, 200)}px`; };
  question.addEventListener('input', fit);

  const show = (userText, answer) => {
    const { turn, details: panel } = answerCard(context, userText, answer);
    empty.hidden = true;
    log.append(turn);
    turn.append(panel);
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
    const [waiting, done] = waitingFor(id, text, youBubble, cancel, where.here, where.cloud.far);
    log.append(waiting);
    waiting.style.scrollMarginBottom = `${send.offsetHeight}px`; // keeps Cancel above the fixed question box
    waiting.scrollIntoView({ block: 'end' });
    try {
      const answer = await api('POST', `/workspaces/${id}/ask`,
        { conversationId: chat.number, question: text, replyTo: chat.replyTo, ...(tables && { tables }), ...(where.here ? { notice: where.cloud.notice, cloudModel: where.cloud.model, cloudValues: where.values } : {}) }, cancel.signal);
      chat.number = answer.conversationId;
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
    chat.replyTo = null;
    chat.number = pick.value ? Number(pick.value) : null;
    empty.hidden = !!chat.number;
    chatChanged?.();
    // A new chat offers what was saved since the screen was opened.
    if (!chat.number) offer(await savedList());
    else (await api('GET', `/workspaces/${id}/conversations/${chat.number}`)).forEach(m => show(m.userText, m));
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

  // What answerCard() needs from this screen (the contract is at the top of answer.js).
  const context = { id, workspace, cloud: where.cloud, known, chat, question, send, askAgain, isFirst: () => !log.childElementCount };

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
  chatChanged = chatTools({ id, head: chatHead, pick, fresh, past, current: () => chat.number });
}

