// ---- AI on this computer ----

const gigabytes = bytes => `${(bytes / 1e9).toFixed(1)} GB`;
const megabytes = bytes => Math.round(bytes / 1e6).toLocaleString('en-US');
const aiLink = id => el('a', { href: `#/w/${id}/ai` }, 'Open AI setup');

// The server refuses these for every other account; the screen only says so.
const ownerOnly = 'Only the first account can change the AI settings.';

// The built-in models and their state. Redraws every second while a download runs; the download itself
// does not need the screen.
function aiModels(onDraw) {
  const node = el('div', { className: 'ai' });
  let timer, problem = null, canChange;

  const act = async work => {
    problem = null;
    try { await work(); } catch (error) { problem = error; }
    await draw();
  };

  const control = (key, label, work) => {
    const b = button(label, 'small', null, () => act(work));
    b.dataset.key = key;
    return b;
  };

  function state(m, ai) {
    const running = ai.engine.state === 'running';
    const download = () => api('POST', `/ai/models/${m.id}/download`);
    if (m.state === 'ready') return [badge('Ready', 'good')];
    if (m.state === 'downloading') {
      return [el('progress', { max: 100, value: m.percent, ariaLabel: `Downloading ${m.name}` }),
        el('small', {}, `${megabytes(m.doneBytes)} of ${megabytes(m.downloadBytes)} MB`),
        canChange && control(`stop-${m.id}`, 'Stop', () => api('DELETE', `/ai/models/${m.id}/download`))];
    }
    if (m.state === 'verifying') return [el('small', {}, el('span', { className: 'spinner', ariaHidden: 'true' }), 'Checking the file...')];
    // Someone else adds the models of a remote engine: there is nothing to press.
    if (m.state === 'not_offered' || (m.state === 'not_installed' && ai.engine.remote && !hosted)) return [el('small', { className: 'why' }, m.message)];
    if (m.state === 'too_little_memory' || m.state === 'not_enough_disk') return [el('small', { className: 'why' }, here(m.message))];
    if (ai.engine.remote) return [];
    if (!running) return [];
    if (m.state === 'failed') return [el('small', { className: 'why bad' }, here(m.message)), canChange && control(`get-${m.id}`, 'Try again', download)];
    return [canChange && control(`get-${m.id}`, `Download ${gigabytes(m.downloadBytes)}`, download)];
  }

  function row(m, ai) {
    const radio = el('input', { type: 'radio', name: 'model', id: `model-${m.id}`, value: m.id,
      checked: ai.selected === m.id, disabled: !canChange || m.state !== 'ready' });
    radio.dataset.key = `model-${m.id}`;
    radio.addEventListener('change', () => act(() => api('PUT', '/ai/selected', { modelId: m.id })));
    const tone = `${ai.selected === m.id ? ' chosen' : ''}${m.state === 'too_little_memory' || m.state === 'not_offered' ? ' blocked' : ''}`;
    return el('li', { className: `model${tone}` }, radio,
      el('div', { className: 'about' }, el('label', { htmlFor: radio.id }, el('strong', {}, m.name), ' ', el('span', { className: 'muted' }, m.model)),
        el('small', {}, away(ai) ? '' : `${m.about} ${gigabytes(m.downloadBytes)}. `,
          el('a', { href: m.licenceUrl, target: '_blank', rel: 'noreferrer' }, `Licence: ${m.licence}`))),
      el('div', { className: 'state' }, ...state(m, ai)));
  }

  async function draw() {
    clearTimeout(timer);
    let ai;
    try {
      canChange ??= (await api('GET', '/ai/options')).canChange;
      ai = await api('GET', '/ai');
    } catch (error) { node.replaceChildren(formError(error)); return; }
    const focused = node.contains(document.activeElement) ? document.activeElement.dataset.key : null;
    const cloudAnswers = node.dataset.out ? node.dataset.out === 'yes' : cloudOf(ai).on;
    const retry = () => el('p', {}, control('retry', 'Try again', () => Promise.resolve()));
    node.replaceChildren(...[
      away(ai)
        ? (ai.engine.state !== 'running' || !ai.selected) && !cloudAnswers && callout('bad', awayTitle(), el('p', {}, 'Saved questions still work. Try again later.'), retry())
        : ai.engine.state !== 'running' && callout('bad', here(ai.engine.message), !cloudAnswers && el('p', {}, here('Start Ollama on this computer, then try again.')), retry()),
      problem && formError(problem),
      !canChange && el('p', { className: 'muted owner-only' }, ownerOnly),
      el('ul', { className: 'models' }, ...ai.models.map(m => row(m, ai))),
      !away(ai) && el('p', { className: 'muted machine' }, here(`This computer: ${ai.machine.memoryGb} GB memory, ${ai.machine.cores} cores. ${ai.machine.message}`)),
    ].filter(Boolean));
    if (focused) node.querySelector(`[data-key="${focused}"]`)?.focus();
    onDraw?.(ai);
    if (node.isConnected && ai.models.some(m => m.state === 'downloading' || m.state === 'verifying')) timer = setTimeout(draw, 1000);
  }

  return [node, draw];
}

// The card "Cloud AI". `changed` gets the new state after each action. An account that may not change the AI settings
// sees the state and the usage, and no control. A redraw happens after an action only, never while a key is typed.
function cloudCard(onDraw) {
  const node = el('div', {});
  let problem = null, canChange, chosen = null, busy = false;

  // One action at a time: turning on asks the service about the key, which can take seconds.
  const act = async work => {
    if (busy) return;
    busy = true;
    problem = null;
    node.append(el('p', { className: 'muted', role: 'status' }, el('span', { className: 'spinner', ariaHidden: 'true' }), 'Working...'));
    try { await work(); } catch (error) { problem = error; }
    busy = false;
    await draw();
    cloudLineState.redraw();
  };

  const control = (name, label, kind, work) => {
    const b = button(label, kind, null, () => work(b));
    b.dataset.key = name;
    return b;
  };

  function keyRows(cloud, [id, to]) {
    const has = cloud.hasKey(id);
    const title = el('h3', {}, to, ' ', badge(has ? 'Key stored' : 'No key', has ? 'good' : ''));
    if (!canChange) return el('div', {}, title);
    const [row, box] = field(`Key for ${to}`, { type: 'password', required: true, maxLength: 512, autocomplete: 'new-password' },
      id === 'openrouter' ? 'Also set your OpenRouter account to zero data retention only.' : '');
    box.dataset.key = `key-${id}`;
    const save = form('Save key', async () => {
      const typed = box.value;
      box.value = '';
      await api('PUT', `/ai/cloud/keys/${id}`, { key: typed });
      // The card now reads "Key stored"; the keyboard stays at this service.
      await draw();
      node.querySelector(`[data-key="key-${id}"]`)?.focus();
      cloudLineState.redraw();
    }, row);
    // The screen's one filled button is not this one.
    save.querySelector('button').className = '';
    const remove = has && control(`remove-${id}`, 'Remove key', 'small', () => act(() => api('DELETE', `/ai/cloud/keys/${id}`)));
    return el('div', {}, title, save,
      has && el('p', {}, remove), has && el('p', { className: 'muted' }, `After removing it, revoke the key at ${to} as well.`));
  }

  function choice(cloud) {
    if (!cloud.offered.length) return el('p', {}, 'No cloud model has been tested yet.');
    const [row, pick] = select('Cloud model', cloud.offered.map((m, i) => [String(i), `${m.name}, ${services[m.provider]}`]), '0');
    const used = cloud.offered.findIndex(m => m.provider === (chosen?.provider ?? cloud.provider) && m.model === (chosen?.model ?? cloud.model));
    pick.value = String(Math.max(used, 0));
    pick.dataset.key = 'cloud-model';
    pick.disabled = !canChange;
    const need = el('p', { className: 'muted' });
    const on = control('cloud-on', cloud.on ? 'Use this model' : 'Turn on', '', async opener => {
      const entry = cloud.offered[pick.value];
      const to = services[entry.provider];
      const model = entry.name;
      const yes = await confirmSend(opener, 'Turn on a cloud model?', [
        cloud.far ? `Workspaces that allow it will be answered by ${model} at ${to}, over the internet. No workspace uses the cloud until its owner allows it in Settings.`
          : here(`Workspaces that allow it will be answered by ${model} at ${to}, over the internet, not on this computer. Every workspace stays on this computer until its owner allows the cloud for it in Settings.`),
        'With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL.',
        'Lists of column values are not sent. The owner of a workspace can allow them in its Settings.',
        'The app never sends result rows, the database address or login, or the SQL of a view. Descriptions, meanings and questions are sent as written, so a name or number typed into them is sent too.',
        `What was sent cannot be taken back. ${to} charges your account for each question, and its terms decide what it keeps.`,
        'Saved questions are still answered here, with nothing sent.',
      ], 'Turn on', cloud.far);
      if (yes) await act(() => api('PUT', '/ai/cloud', { on: true, provider: entry.provider, model: entry.model, notice: cloud.notice }));
    });
    const ready = () => {
      const entry = cloud.offered[pick.value];
      chosen = entry;
      on.disabled = !cloud.hasKey(entry.provider);
      need.textContent = on.disabled ? `Save a key for ${services[entry.provider]} first.` : '';
      need.hidden = !on.disabled;
      // Nothing to change while the chosen model is the one in use.
      on.hidden = cloud.on && entry.provider === cloud.provider && entry.model === cloud.model;
    };
    pick.addEventListener('change', ready);
    ready();
    return el('div', {}, row, canChange && need, canChange && el('p', {}, on));
  }

  function usage({ callsToday, limit, promptTokens, outputTokens, costMicroUsd }) {
    const number = value => (value ?? 0).toLocaleString('en-US');
    return el('dl', { className: 'facts' }, el('dt', {}, 'Cloud questions today'), el('dd', {}, `${number(callsToday)} of ${number(limit)}`),
      el('dt', {}, 'Tokens, last 30 days'), el('dd', {}, `${number(promptTokens)} in, ${number(outputTokens)} out`),
      costMicroUsd != null && el('dt', {}, 'Reported cost, last 30 days'), costMicroUsd != null && el('dd', {}, dollars(costMicroUsd)));
  }

  async function draw() {
    let ai;
    try {
      canChange ??= (await api('GET', '/ai/options')).canChange;
      ai = await api('GET', '/ai');
    } catch (error) { node.replaceChildren(formError(error)); return; }
    const cloud = cloudOf(ai);
    const focused = node.contains(document.activeElement) ? document.activeElement.dataset.key : null;
    node.replaceChildren(...[
      cloud.problem && callout('warn', cloud.problem),
      problem && formError(problem),
      el('p', { className: 'answers' }, icon(cloud.on ? 'external' : 'check'), cloud.on ? `On: ${cloud.name} at ${cloud.to}.`
        : cloud.far ? 'Off. Every question is answered by the AI model on another computer.' : here('Off. Every question is answered on this computer.')),
      !canChange && el('p', { className: 'muted owner-only' }, ownerOnly),
      cloud.on && canChange && el('p', {}, control('cloud-off', 'Turn off', '', () =>
        act(() => api('PUT', '/ai/cloud', { on: false, provider: cloud.provider, model: cloud.model, notice: cloud.notice })))),
      el('div', { className: 'cloud-parts' }, choice(cloud),
        ...Object.entries(services).map(service => keyRows(cloud, service)),
        el('div', {}, el('h3', {}, 'Use so far', info('The daily limit is shared by all accounts.')), usage(cloud.usage))),
    ].filter(Boolean));
    if (focused) (node.querySelector(`[data-key="${focused}"]:not([hidden]):not(:disabled)`)
      ?? node.querySelector('[data-key="cloud-off"], [data-key="cloud-model"]'))?.focus();
    onDraw(ai);
  }

  return [card('Cloud AI', node), draw];
}

async function aiSetup(view, id) {
  const next = button('Continue', 'primary', null, async () => {
    const workspace = await api('GET', `/workspaces/${id}`);
    location.hash = `#/w/${id}/${hasSchema(workspace) ? 'ask' : 'connect'}`;
  });
  next.disabled = true;
  view.classList.add('rest');
  const workspace = await api('GET', `/workspaces/${id}`);
  const { settings } = workspace;
  const lead = el('p', { className: 'muted' });
  const title = el('h1', {}, 'Set up the AI');
  // Where the person cannot set the model up, the step only shows its state.
  const gate = ai => {
    title.textContent = away(ai) ? 'The AI model' : 'Set up the AI';
    next.disabled = !(ai.selected || cloudOf(ai).on);
    if (away(ai)) next.disabled = false;
  };
  const [models, draw] = aiModels(gate);
  // The words are about the whole installation, and name sample values when this workspace sends them.
  const [cloud, drawCloud] = cloudCard(ai => {
    const where = whereOf(ai, settings);
    const { to, name: model } = where.cloud;
    lead.textContent = !where.cloud.on && away(ai)
      ? `The AI runs on ${hosted ? 'a server set up for this demo' : 'another computer, set by the person who runs this app'}. Your questions${settings.shareDataValues ? ', details of your schema and the value lists of columns' : ' and details of your schema'} are sent to it. Result rows are not sent.`
      : !where.cloud.on
      ? here('The AI runs on this computer. This app sends your data to no other computer. Ollama, the program that runs the AI, makes its own internet connections.')
      : where.values
        ? `The AI is ${model} at ${to}. Your questions, details of your schema and sample values are sent over the internet. Result rows are not sent.`
        : `The AI is ${model} at ${to}. Your questions and details of your schema are sent over the internet. Result rows are not sent.`;
    gate(ai);
  });
  view.append(el('div', { className: 'page-head' }, el('div', {}, el('div', { className: 'title' }, title, workspaceLine(workspace)), lead)),
    el('div', { className: 'cols ai-board' }, card(here('AI on this computer'), models), cloud), el('div', { className: 'actions end' }, next));
  await Promise.all([draw(), drawCloud()]);
}

