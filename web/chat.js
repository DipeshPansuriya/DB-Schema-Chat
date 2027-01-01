// The chat arrangement: earlier chats at the left, the conversation, and "About this answer" at the right. Below 80rem
// the last is a drawer, and below 66rem the chats fold out from one line.
const DOCK_WIDE = '(min-width: 80rem)';
const CHATS_FOLD = '(max-width: 66rem)';

// For other screens:
//   askInChat(workspaceId, question, send)  opens Chat of that workspace with the question in the box; `send` true also
//                                           sends it.
//   #/w/<workspaceId>/ask?chat=<number>     opens that chat.
// ---- handed to Chat ----
// `ask`: what a press on another screen left for the Chat screen. `quiet`: stops the run the screen made by itself.
const chatNext = { ask: null, quiet: null, stopped: 0 };
function stopQuietRun() {
  if (!chatNext.quiet) return;
  chatNext.quiet.abort();
  chatNext.quiet = null;
  chatNext.stopped = Date.now();
}
// The server frees the person a moment after a stopped run: a question refused as busy just then is sent once more.
async function pastStoppedRun(send, wait = () => new Promise(done => setTimeout(done, 1000))) {
  try {
    return await send();
  } catch (error) {
    if (error.code !== 'BUSY' || Date.now() - chatNext.stopped > 10000) throw error;
    await wait();
    return send();
  }
}
// A press on a link to a chat: only a chat opened by a press reads its rows by itself. A press that opens another tab
// or window leaves nothing here.
function pressedChat(event, id, chat) {
  if (event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  chatNext.ask = { id: String(id), chat };
}
// ---- end of handed to Chat ----
function askInChat(id, question, send = false) {
  chatNext.ask = { id: String(id), question, send };
  const address = `#/w/${id}/ask`;
  // The same address does not draw the screen again by itself.
  if (location.hash === address) route();
  else location.hash = address;
}

// Calls `apply` now and when the window crosses the width; the listener leaves with the screen.
function onWidth(query, node, apply) {
  const list = matchMedia(query);
  const changed = () => (node.isConnected ? apply(list.matches) : list.removeEventListener('change', changed));
  list.addEventListener('change', changed);
  apply(list.matches);
}

// Holds the `details` of every turn and shows the one of the selected answer. A press on a turn selects it.
function answerPanel(area) {
  const body = el('div', {});
  const none = el('p', { className: 'muted panel-none' }, 'Ask a question to see how it was worked out.');
  const node = el('dialog', { className: 'details-panel', ariaLabel: 'About this answer' },
    el('form', { method: 'dialog' }, el('h2', {}, 'About this answer'),
      el('button', { className: 'ghost iconbtn', ariaLabel: 'Close' }, icon('close'))),
    none, body);
  const parts = new WeakMap();
  let selected = null;
  const close = () => { if (!node.classList.contains('docked') && node.open) node.close(); };
  const pick = turn => {
    selected?.classList.remove('selected');
    selected = turn;
    const details = turn && parts.get(turn);
    // An empty one shows nothing, and its turn is not marked.
    if (details?.childElementCount) turn.classList.add('selected');
    body.replaceChildren(...(details ? [details] : []));
    none.hidden = !!turn;
  };
  area.addEventListener('click', event => {
    const turn = event.target.closest('article');
    if (!turn || !parts.has(turn)) return;
    // The same one again is left alone, so that the focus inside it stays.
    if (turn !== selected) pick(turn);
    if (event.target.closest('[data-open=details]') && !node.classList.contains('docked')) node.showModal();
  });
  onWidth(DOCK_WIDE, node, wide => {
    if (node.open) node.close();
    node.classList.toggle('docked', wide);
    // Not show(): that would take the focus.
    node.toggleAttribute('open', wide);
  });
  return {
    node,
    close,
    add(turn, details) {
      parts.set(turn, details);
      if (details.childElementCount) {
        const card = turn.querySelector('.bubble') ?? turn.lastElementChild;
        const open = button('Show details', 'ghost small show-details');
        open.dataset.open = 'details';
        open.setAttribute('aria-haspopup', 'dialog');
        card.classList.add('has-details');
        card.append(open);
      }
      pick(turn);
    },
    clear() {
      close();
      pick(null);
    },
  };
}

async function ask(view, id, next) {
  // The saved questions are only examples here: without them the generated ones are shown.
  const savedList = () => api('GET', `/workspaces/${id}/examples`).catch(() => []);
  const own = api('GET', `/workspaces/${id}`);
  const [workspace, past, { doc }, ai, saved, kept] = await Promise.all([own, api('GET', `/workspaces/${id}/conversations`),
    api('GET', `/workspaces/${id}/knowledge`), api('GET', '/ai'), connectionOf(id, own), savedList()]);
  const chosen = ai.models.find(m => m.id === ai.selected);
  // The stored descriptions, as last read: what "Used in this answer" shows.
  const known = { doc };
  const where = whereOf(ai, workspace.settings);
  // Opening Chat loads the model, so the first question does not wait for it. Not for a workspace answered elsewhere.
  if (chosen && !where.here) api('POST', '/ai/load').catch(() => {});
  const log = el('div', { id: 'log', ariaLive: 'polite' });
  const empty = el('div', { className: 'welcome empty' });
  const sample = el('div', {}); // the example answer of a sample workspace
  const area = el('div', { className: 'log' });
  const panel = answerPanel(area);
  // The open chat: its number, the message a reply answers, and the question that was asked back about.
  const chat = { number: null, replyTo: null, before: '' };
  let pickedTables; // the tables the person chose, for the next question only
  let chatChanged; // what follows another chat being open (chats.js)
  const question = el('textarea', { rows: 1, required: true, maxLength: 2000, ariaLabel: 'Your question', placeholder: 'Ask about your data' });
  const fit = () => { question.style.height = 'auto'; question.style.height = `${Math.min(question.scrollHeight, 200)}px`; };
  question.addEventListener('input', fit);
  const fill = text => { question.value = text; fit(); question.focus(); };
  const clearSample = () => sample.replaceChildren();

  const show = (userText, answer) => {
    const { turn, details, rerun } = answerCard(context, userText, answer);
    turn.rerun = rerun;
    empty.hidden = true;
    log.append(turn);
    panel.add(turn, details);
    return turn;
  };

  const status = el('div', { role: 'status' });
  const action = el('button', { className: 'primary send iconbtn', ariaLabel: 'Ask', title: 'Ask (Enter)' }, icon('send'));
  const source = whereLine(ai, where);
  // A phone has no room for the line, unless the question leaves the computer.
  const local = chosen && !where.here && !where.cloud.far;
  const examples = el('div', { className: 'chips' });
  const checked = el('h3', { hidden: true, className: 'sr' }, 'Checked questions');
  const tiles = el('div', { className: 'starter-tiles', hidden: true });
  const send = el('form', { className: 'composer' }, status, checked, examples, el('div', { className: 'ask' }, question, action),
    el('p', { className: `muted meta${local ? ' local' : ''}` }, source, info('Press Enter to ask. Shift+Enter starts a new line.')),
    ...[!where.here && (!chosen || ai.engine.state !== 'running')
      && el('p', { className: 'muted meta' }, 'New questions cannot be answered now. Saved questions still work.')].filter(Boolean));
  send.addEventListener('submit', async event => {
    event.preventDefault();
    const text = question.value.trim();
    if (!text || action.disabled) return;
    action.disabled = true;
    status.replaceChildren();
    stopQuietRun();
    empty.hidden = true;
    clearSample();
    if (!log.childElementCount) panel.clear();
    const tables = pickedTables;
    pickedTables = undefined;
    const cancel = new AbortController();
    const [waiting, done] = waitingFor(id, text, youBubble, cancel, where.here, where.cloud.far);
    log.append(waiting);
    place();
    waiting.style.scrollMarginBottom = `${send.offsetHeight}px`; // keeps Cancel above the fixed question box
    waiting.scrollIntoView({ block: 'end' });
    try {
      const answer = await pastStoppedRun(() => api('POST', `/workspaces/${id}/ask`,
        { conversationId: chat.number, question: text, replyTo: chat.replyTo, ...(tables && { tables }), ...(where.here ? { notice: where.cloud.notice, cloudModel: where.cloud.model, cloudValues: where.values } : {}) }, cancel.signal));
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

  const pick = { value: '' }; // the chat chosen in the list, '' for a new one
  // A reopened chat has no rows: the server keeps none.
  const earlier = el('p', { className: 'muted small', hidden: true }, 'Earlier chat.', info(workspace.hasConnection
    ? 'Result rows are not kept: press Show the result to see them again.' : 'Result rows are not kept.'));
  let loads = 0;
  // `pressed`: the chat was opened by a press in the app, not by an address alone.
  const load = async pressed => {
    const mine = ++loads;
    stopQuietRun();
    log.replaceChildren();
    status.replaceChildren();
    clearSample();
    panel.clear();
    earlier.hidden = true;
    chat.replyTo = null;
    chat.number = pick.value ? Number(pick.value) : null;
    empty.hidden = !!chat.number;
    chatChanged?.();
    place();
    // A new chat offers what was saved since the screen was opened.
    if (!chat.number) { offer(await savedList()); return; }
    try {
      const messages = await api('GET', `/workspaces/${id}/conversations/${chat.number}`);
      // Another chat or screen was opened meanwhile.
      if (mine !== loads || !view.isConnected) return;
      messages.forEach(m => show(m.userText, m));
      earlier.hidden = !messages.some(m => m.sql);
      // The newest question is what a person came back to.
      log.lastElementChild?.scrollIntoView({ block: 'start' });
      // The latest answer reads its rows again by itself, once each time the chat is pressed open.
      const again = log.lastElementChild?.rerun;
      if (!again || !pressed) return;
      earlier.hidden = true;
      const cancel = chatNext.quiet = new AbortController();
      again(cancel).then(ok => {
        if (chatNext.quiet === cancel) chatNext.quiet = null;
        if (!ok && mine === loads) earlier.hidden = false;
      });
    } catch (error) {
      status.replaceChildren(formError(error));
    }
  };
  const chats = el('details', { className: 'chats' }, el('summary', {}, icon('chat'), ' Earlier chats'));
  chats.addEventListener('keydown', event => {
    if (event.key !== 'Escape' || event.defaultPrevented || !matchMedia(CHATS_FOLD).matches) return;
    chats.open = false;
    chats.querySelector('summary').focus();
  });
  const openChat = number => {
    pick.value = number ? String(number) : '';
    load(true);
    if (!matchMedia(CHATS_FOLD).matches) return;
    chats.open = false;
    chats.querySelector('summary').focus();
  };
  const fresh = button('New chat', 'new', 'plus', () => { openChat(null); question.focus(); });

  // The same question in a new chat, so that the wrong SQL is not context for it. `tables`: the ones the person chose.
  async function askAgain(text, tables) {
    panel.close();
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
  // Saved questions that still work, newest first; with none, the generated ones.
  const offer = kept => {
    const mine = kept.filter(q => !q.problem).slice(0, 3).map(q => q.question);
    checked.hidden = !mine.length;
    examples.replaceChildren(...(mine.length ? mine : generated).map(text =>
      button(text, 'chip', null, () => { question.value = text; fit(); question.focus(); })));
    starters({ box: examples, tiles, heading: checked, saved: kept, doc: known.doc, workspace, pick: fill });
  };
  offer(kept);
  empty.append(...[el('h2', {}, `What do you want to know about ${workspace.name}?`,
    workspace.hasConnection ? info('Saved questions give checked answers. A new question gets a draft that you must check.') : ''),
    workspace.hasConnection ? false
      : workspace.schemaSource
      ? el('p', {}, 'No database is connected. A new question gets SQL as a draft, checked against your schema and not run.')
      : el('p', {}, el('a', { href: `#/w/${id}/connect` }, 'Connect a database'), takesSchemaFile() ? ' or add a schema file before you ask your first question.' : ' before you ask your first question.'),
    notRead(saved),
    !chosen && where.kept && el('p', {}, where.cloud.far ? 'This workspace does not use the cloud, and no AI model is ready. Choose one in AI setup, or allow the cloud in Settings.'
      : here('This workspace is answered on this computer only, and no AI model is ready here. Set one up in AI setup, or untick the box in Settings.'),
      ' ', aiLink(id), ' ', el('a', { href: `#/w/${id}/settings` }, 'Open Settings')),
    !chosen && !where.cloud.on && (away(ai) ? el('p', {}, ai.engine.message)
      : el('p', {}, ai.engine.state === 'running' ? 'No AI model is ready. ' : here(`${ai.engine.message} `), aiLink(id))),
    exampleButton(workspace, () => {
      const example = exampleAnswer();
      sample.replaceChildren(example.turn);
      panel.add(example.turn, example.details);
      // The example takes the place of the welcome; New chat brings that back.
      empty.hidden = true;
      example.turn.tabIndex = -1;
      example.turn.focus();
    })].filter(Boolean));

  view.classList.add('chat');
  const title = titleRow('New chat', workspace);
  // The conversation stands at the foot of its column, by the question box.
  const flow = el('div', { className: 'flow' }, earlier, empty, sample, log);
  area.append(...[title, !past.length && steps(id, 'ask', { ai: away(ai) || !!chosen || where.here, connect: hasSchema(workspace) }),
    flow].filter(Boolean));
  const talk = el('div', { className: 'talk' }, area, send);
  view.append(el('div', { className: 'chatwrap' }, chats, talk, panel.node));
  // A new chat has the question box right under its heading, and the large starter questions under the box. Once
  // there is something to read, the box is at the foot and the row of small questions stands over it.
  const place = () => {
    const first = !chat.number && !log.childElementCount && !sample.childElementCount;
    const held = send.contains(document.activeElement) ? document.activeElement : null;
    if (first ? send.previousSibling !== empty : send.parentNode !== talk) {
      if (first) empty.after(send);
      else talk.append(send);
      held?.focus({ preventScroll: true });
    }
    if (first) flow.append(tiles);
    tiles.hidden = !first || !tiles.childElementCount;
    talk.classList.toggle('tiled', !tiles.hidden);
  };
  const sized = new ResizeObserver(() => requestAnimationFrame(place));
  sized.observe(log);
  sized.observe(sample);
  sized.observe(empty);
  place();
  onWidth(CHATS_FOLD, chats, narrow => { chats.open = !narrow; });
  const heading = title.querySelector('h1');
  chatChanged = chatTools({ id, side: chats, fresh, heading, past, current: () => chat.number, open: openChat });
  // In a chat with one question the title says it: the bubble under it is not shown as a second, same line.
  const once = () => {
    const all = log.querySelectorAll('.you');
    for (const bubble of all) bubble.classList.toggle('sr', all.length === 1 && bubble.textContent === heading.textContent);
  };
  const said = new MutationObserver(once);
  said.observe(log, { childList: true, subtree: true });
  said.observe(heading, { childList: true, characterData: true, subtree: true });
  once();

  const wanted = Number(new URLSearchParams(location.hash.split('?')[1]).get('chat'));
  if (Number.isSafeInteger(wanted) && wanted > 0) {
    pick.value = String(wanted);
    await load(next?.id === String(id) && next.chat === wanted);
  } else if (!log.childElementCount) question.focus({ preventScroll: true });
  if (next?.id === String(id) && next.question) {
    fill(next.question);
    if (next.send) send.requestSubmit();
  }
}

