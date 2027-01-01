// The link to the Superset a person already runs: its state on the page, its fields in a popup. `fields` is the card of
// supersetCard; `stored` gives the settings as saved, `save` stores the three fields of the link.
function supersetTile(fields, stored, save) {
  const [, how, wrong, runs, ...rows] = fields.children;
  const [address, number, schema] = rows.map(row => row.querySelector('input'));
  const state = el('p', {});
  const open = button('Set up', 'small', null, async () => {
    const typed = () => [address.value, number.value, schema.value].join('\n');
    const before = typed();
    const yes = await editPopup({
      title: 'Open results in Superset',
      body: [el('p', {}, 'Your database must be added in your Superset first.', info([how.textContent, wrong.textContent])), runs, ...rows],
      changed: () => typed() !== before,
      save,
      opener: open,
    });
    // Closed without saving: the fields hold what is stored again, so a later Save sends nothing new.
    const now = stored();
    address.value = now.supersetUrl ?? '';
    number.value = now.supersetDatabaseId ?? '';
    schema.value = now.supersetSchema ?? '';
    draw();
    if (yes) toast('Superset link saved.');
  });
  const draw = () => {
    const now = stored();
    const on = !!now.supersetUrl && !!now.supersetDatabaseId;
    state.replaceChildren(badge(on ? 'On' : 'Not set up', on ? 'good' : ''), on ? ` ${now.supersetUrl}` : ' Open a result in your own Superset.');
    open.querySelector('span').textContent = on ? 'Change' : 'Set up';
  };
  draw();
  return { node: card('Open results in Superset', state, open), draw };
}

// Who is signed in, and a new password.
function accountCard(me) {
  const change = button('Change password', 'small', null, async () => {
    const { rows, current, next } = passwordFields();
    const yes = await editPopup({
      title: 'Change password',
      body: rows,
      saveLabel: 'Change',
      changed: () => !!(current.value || next.value),
      save: () => changePassword(current.value, next.value),
      opener: change,
    });
    if (yes) toast('Password changed. Your other sign-ins have ended.');
  });
  return card('Account', el('p', {}, me.email), change);
}

// The end of Settings: the same box as under Admin.
function deleteCard(id, workspace) {
  if (workspace.canDelete === false) return card('Delete this workspace', el('p', { className: 'muted' }, keptForDemo));
  const drop = button('Delete workspace', 'small', null, () => deleteBox({ ...workspace, id }, drop, () => afterDelete(workspace.name)));
  return card('Delete this workspace', el('p', {}, 'Removes this workspace from the app. Your database is not touched.'), drop);
}

async function settings(view, id) {
  view.classList.add('rest');
  const [workspace, { options: o, defaults: d, canChange }, ai, me] = await Promise.all(
    [api('GET', `/workspaces/${id}`), api('GET', '/ai/options'), api('GET', '/ai'), api('GET', '/auth/me')]);
  const { settings: s } = workspace;
  let where = whereOf(ai, s);
  // What the screen last showed as stored: the server opens nothing when it has changed since.
  let shown = s;
  const { cloud } = where;
  const { to, name: model } = cloud;
  const notes = ai => ai.models.filter(m => m.state === 'ready' && m.message).map(m => here(` ${m.name}: ${m.message}`)).join('');
  const engine = el('p', { className: 'muted engine' });
  // Which AI answers, in plain words with a mark.
  const answers = el('p', { className: 'answers' });
  const showAnswers = ai => {
    const running = ai.engine.state === 'running';
    const chosen = ai.models.find(m => m.id === ai.selected);
    const [tone, words] = where.here ? ['good', `${model}, at ${to}`]
      : !running ? ['bad', 'The AI is not running']
      : !chosen && !away(ai) ? ['warn', 'No AI model is chosen yet']
      : ['good', away(ai) ? 'The AI model is ready' : `${chosen.name} is ready`];
    answers.replaceChildren(badge(words, tone));
  };
  const showEngine = ai => { showAnswers(ai); engine.textContent = away(ai)
    ? `AI model: ${ai.engine.state === 'running' && ai.selected ? 'available' : 'not available right now'}.`
    : `Engine: Ollama ${ai.engine.version ?? '(not running)'}.${notes(ai)}`; };
  const [models, draw] = aiModels(showEngine);
  // The "start Ollama" line is for a workspace answered here.
  models.dataset.out = where.here ? 'yes' : 'no';
  const slider = (label, max, value, standard) => {
    const [row, input] = field(label, { type: 'number', min: 1, max, value, required: true }, `Default: ${standard}.`);
    const range = el('input', { type: 'range', min: 1, max, value, ariaLabel: `${label} slider` });
    // The label element names its first control only, which is the slider.
    input.ariaLabel = label;
    range.addEventListener('input', () => { input.value = range.value; });
    input.addEventListener('input', () => { range.value = input.value; });
    row.classList.add('slider');
    row.insertBefore(range, input);
    return [row, input];
  };
  const [rowsRow, maxRows] = slider('Max rows', 5000, s.maxRows, 500);
  const [timeoutRow, timeout] = slider('Query timeout (seconds)', hosted ? 30 : 300, s.timeoutSeconds, 30);
  // Its hint is written by `explain`, which follows the boxes.
  const [shareRow, share] = check('Share data values with the AI', s.shareDataValues, ' ');
  const [localRow, localOnly] = check(cloud.far ? 'Answer this database without the cloud' : here('Answer this database on this computer only'), s.localOnly !== false);
  const [valuesRow, cloudValues] = check('Also send sample values to the cloud model', s.shareDataValuesCloud === true);
  const localNote = el('p', { className: 'muted', role: 'status' });
  const explain = () => {
    localNote.textContent = localOnly.checked && cloud.far
      ? `Nothing about this database is sent to ${to}. Questions are answered by the AI model on another computer.`
      : localOnly.checked
      ? here(`Nothing about this database is sent to ${to}. Questions are answered by the AI on this computer.`)
      : `Questions about this database are sent to ${to}, with the names and meanings of its tables and columns. Result rows are never sent.`;
    cloudValues.disabled = localOnly.checked;
    shareRow.querySelector('small').textContent = (!cloud.on || localOnly.checked) && cloud.far
      ? 'Sample values. They only reach the AI model on another computer. Default: on.'
      : !cloud.on || localOnly.checked
      ? here('Sample values. They only reach the AI on this computer. Default: on.')
      : share.checked && cloudValues.checked
        ? `Sample values. They are sent to ${to} with your questions. Default: on.`
        : `Sample values. They are not sent to ${to} unless you also tick the box below. Default: on.`;
  };
  // A box that lets data out is put back first, and set only after a yes. It counts after Save.
  const lets = (box, out, title, paragraph) => box.addEventListener('change', async () => {
    if (box.checked !== out) return explain();
    box.checked = !out;
    box.checked = await confirmSend(box, title, [paragraph], 'Allow', cloud.far) ? out : !out;
    explain();
  });
  lets(localOnly, false, `Send questions about this database to ${to}?`,
    'With each question the app sends: the names and types of the tables and columns it picks, how they join, their meanings, the description and glossary, your question, and in a follow-up the earlier question and its SQL. What was sent cannot be taken back.');
  lets(cloudValues, true, null,
    `Sample values from this database, such as names of statuses, places or products, will be sent to ${to} with your questions. This cannot be taken back.`);
  share.addEventListener('change', explain);
  explain();

  // App-wide AI options.
  const number = (label, key, min, max, automatic) => {
    const [row, input] = field(label, { type: 'number', min, max, value: o[key] ?? '', required: !automatic },
      automatic ? 'Empty: automatic.' : `Default: ${d[key]}.`);
    return { key, row, input };
  };
  const numbers = [
    number('Longest answer (tokens)', 'maxOutputTokens', 128, 32768), number('Context size (tokens)', 'contextTokens', 2048, 262144),
    number('AI time limit (seconds)', 'modelTimeoutSeconds', 10, 3600), number('Repair attempts', 'maxRepairs', 0, 3),
    number('Processor threads', 'threads', 1, 256, true), number('GPU layers (0: processor only)', 'gpuLayers', 0, 999, true),
  ];
  const [aliveRow, keepAlive] = field('Keep the model loaded', { required: true, pattern: '0|[1-9][0-9]{0,3}[smh]', value: o.keepAlive },
    `For example 30s, 10m, 1h or 0. Default: ${d.keepAlive}.`);
  const [thinkRow, think] = check('Let the model think first', o.think, 'Much slower on small computers. Default: off.');
  for (const input of [...numbers.map(n => n.input), keepAlive, think]) input.disabled = !canChange;
  const note = el('span', { className: 'muted', role: 'status' });
  const reset = button('Reset to defaults', 'small', null, () => {
    const appWide = canChange ? [[keepAlive, d.keepAlive], ...numbers.map(n => [n.input, d[n.key] ?? ''])] : [];
    for (const [input, value] of [[maxRows, 500], [timeout, 30], ...appWide]) {
      input.value = value;
      input.dispatchEvent(new Event('input'));
    }
    share.checked = true;
    localOnly.checked = true;
    cloudValues.checked = false;
    explain();
    if (canChange) think.checked = d.think;
    note.textContent = 'Press Save to keep them.';
  });
  // While the cloud is on, the switch for sample values stands with the two boxes it belongs to.
  const goes = cloud.on && card('Where questions are answered', localRow, localNote, shareRow, valuesRow);
  const advanced = el('details', { className: 'card advanced' }, el('summary', {}, 'Advanced'),
    !cloud.on && shareRow, el('h3', {}, 'How the AI runs'), el('p', { className: 'muted' }, cloud.far ? `These apply to every workspace of this app.${canChange ? '' : ` ${ownerOnly}`}` : here(`These apply to every workspace on this computer.${canChange ? '' : ` ${ownerOnly}`}`)),
    el('div', { className: 'grid' }, ...numbers.map(n => n.row), aliveRow), thinkRow, engine,
    el('div', { className: 'actions' }, reset, note));
  // A wrong value in the closed part must not stop Save silently.
  advanced.addEventListener('invalid', () => { advanced.open = true; }, true);

  const about = el('p', { className: 'muted' });
  const say = () => {
    about.textContent = where.here ? `Answers come from ${model} at ${to}. The models below are not used while the cloud is on.`
      : cloud.far ? 'Runs on another computer. Choosing a model applies at once, from the next question.'
      : here('Runs on this computer. Choosing a model applies at once, from the next question.');
    if (where.kept) about.append(' ', cloud.far ? 'Workspaces that do not use the cloud use the model chosen below.' : here('Workspaces kept on this computer use the model chosen below.'));
  };
  say();
  const superset = supersetCard(s);
  const linkTile = superset.card && supersetTile(superset.card, () => shown, async () => {
    shown = await saveSupersetLink(id, shown, superset.read(), cloud.notice);
  });
  // The models stand in a popup: choosing one applies at once.
  const change = button('Change', 'small', null, async () => {
    const popup = editPopup({ title: 'Choose the AI model', body: [models, el('p', {}, aiLink(id))], saveLabel: 'Done', save: () => {}, opener: change });
    draw();
    await popup;
  });
  change.ariaLabel = 'Change the AI model';

  const saving = form('Save', async () => {
    const options = Object.fromEntries(numbers.map(n => [n.key, n.input.value === '' ? null : Number(n.input.value)]));
    try {
      // Another tab may have changed the cloud since this screen was drawn: a yes for one service is none for another.
      if (!localOnly.checked && cloud.on) {
        const now = cloudOf(await api('GET', '/ai'));
        if (now.on && (now.provider !== cloud.provider || now.notice !== cloud.notice)) {
          throw Object.assign(new Error('The cloud settings changed. Reload this page, then save.'), { code: 'STALE' });
        }
      }
      const linked = superset.read();
      // First the save that can be refused: a refused one changes nothing, also not the AI options.
      shown = await api('PUT', `/workspaces/${id}/settings`, {
        maxRows: Number(maxRows.value), timeoutSeconds: Number(timeout.value), shareDataValues: share.checked,
        shareDataValuesCloud: cloudValues.checked, localOnly: localOnly.checked,
        supersetUrl: linked.supersetUrl,
        supersetDatabaseId: linked.supersetDatabaseId,
        supersetSchema: linked.supersetSchema,
        // The notice and the stored switches this screen showed: the server refuses to let data out under any other.
        notice: cloud.notice,
        shown,
      });
      linkTile?.draw();
    } catch (error) {
      // The boxes are of before: Reload reads the stored settings and draws them again.
      if (error.code !== 'STALE') throw error;
      return el('div', {}, formError(error), el('p', {}, button('Reload', 'small', null, () => route())));
    }
    where = whereOf(ai, { shareDataValues: share.checked, shareDataValuesCloud: cloudValues.checked, localOnly: localOnly.checked });
    say();
    models.dataset.out = where.here ? 'yes' : 'no';
    cloudLineState.redraw();
    try {
      if (canChange) await api('PUT', '/ai/options', { ...options, keepAlive: keepAlive.value, think: think.checked });
    } catch (error) {
      return el('div', {}, callout('warn', 'The workspace settings were saved. The AI options were not.'), formError(error));
    }
    await draw();
    return 'Saved.';
  }, el('div', { className: 'tiles' }, ...[
    card('AI', answers, about, el('div', { className: 'actions' }, change, aiLink(id))),
    goes,
    card('Limits', rowsRow, timeoutRow),
    appearanceCard(),
    accountCard(me),
    linkTile?.node,
    deleteCard(id, workspace),
    // Last and across the width: opening it moves no other card.
    advanced,
  ].filter(Boolean)));
  // Save stays in sight, as the save bar of Your tables does.
  saving.classList.add('settings');
  const title = titleRow('Settings', workspace);
  title.append(info('The AI, and how far a query may go.'));
  view.append(head(title), saving);
  await draw();
}


// Saves the link alone: the stored switches go back as they are, and nothing else on the screen is saved.
function saveSupersetLink(id, shown, link, notice) {
  return api('PUT', `/workspaces/${id}/settings`, {
    maxRows: shown.maxRows, timeoutSeconds: shown.timeoutSeconds, shareDataValues: shown.shareDataValues,
    shareDataValuesCloud: shown.shareDataValuesCloud === true, localOnly: shown.localOnly !== false, ...link, notice, shown,
  });
}
