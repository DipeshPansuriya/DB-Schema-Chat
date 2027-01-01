// ---- where a question goes (ADR 0002) ----

const services = { openrouter: 'OpenRouter', 'ollama-cloud': 'Ollama Cloud' };

// The one place that reads the shape of `cloud` in `GET /ai`. No key is ever in it.
function cloudOf(ai) {
  const c = ai?.cloud ?? {};
  return {
    // The model answers on another computer. In public mode `here` already words that.
    far: ai?.engine?.remote === true && !hosted,
    on: c.on === true, provider: c.provider ?? null, model: c.model ?? null, name: c.name || c.model || '',
    to: services[c.provider] ?? '', notice: c.notice, problem: c.problem ?? null,
    hasKey: id => c.hasKey?.[id] === true,
    offered: c.offered ?? [], // [{ provider, model, name }]
    usage: c.usage ?? {}, // { callsToday, limit, promptTokens, outputTokens, costMicroUsd }
  };
}

// The state of one workspace. `here`: its questions go to the cloud. `kept`: the cloud is on, but not for it.
// Only a stored `false` lets a workspace out.
function whereOf(ai, settings) {
  const cloud = cloudOf(ai);
  const kept = cloud.on && settings?.localOnly !== false;
  const here = cloud.on && !kept;
  return { cloud, kept, here, values: here && settings.shareDataValues === true && settings.shareDataValuesCloud === true };
}

// The line by a question box that says where a question of this workspace goes. The same words on Chat and on Home.
function whereLine(ai, where) {
  const { to, name: model } = where.cloud;
  const chosen = ai.models.find(m => m.id === ai.selected);
  return where.values ? here(`${model} at ${to}. Your question and sample values leave this computer.`)
    : where.here ? here(`${model} at ${to}. Your question leaves this computer.`)
    : chosen ? (where.cloud.far ? `${chosen.name} AI, on another computer` : here(`${chosen.name} AI, on this computer`))
    : away(ai) ? 'AI model not available right now' : ai.engine.state === 'running' ? 'AI not set up' : 'The AI is not running';
}

const dollars = micro => `$${(micro / 1e6).toFixed(4)}`;

// The source that wrote an answer, or null for this computer and for a saved question.
function sourceOf(model, cloud) {
  const at = model?.indexOf(':') ?? -1;
  const id = at < 0 ? '' : model.slice(0, at);
  if (!Object.hasOwn(services, id)) return null;
  const tag = model.slice(at + 1);
  return { to: services[id], model: cloud.offered.find(m => m.provider === id && m.model === tag)?.name ?? tag };
}

// A question with two buttons. The one that keeps the data here has the focus; Enter presses it and Escape is the
// same as pressing it. In a window too small for the whole box the focus is on its first part instead, so that it is
// read from the top. The focus goes back to where it was.
function confirmSend(opener, title, paragraphs, yes, far) {
  return new Promise(resolve => {
    const box = el('dialog', {});
    const keep = button(far ? 'Do not send to the cloud' : here('Keep on this computer'), 'primary', null, () => box.close());
    const text = el('div', { id: 'send-text' }, ...paragraphs.map(p => el('p', {}, p)));
    box.append(...[title && el('h2', { id: 'send-title' }, title), text,
      el('div', { className: 'actions' }, keep, button(yes, '', null, () => box.close('yes')))].filter(Boolean));
    box.setAttribute('aria-labelledby', title ? 'send-title' : 'send-text');
    box.addEventListener('close', () => { box.remove(); opener.focus(); resolve(box.returnValue === 'yes'); });
    opener.closest('.page').append(box);
    box.showModal();
    keep.focus();
    if (box.scrollHeight > box.clientHeight) {
      const first = box.firstElementChild;
      first.tabIndex = -1;
      first.focus();
      box.scrollTop = 0;
    }
  });
}

// The line in the side bar. A screen that changes the state draws it again.
const cloudLineState = { redraw: () => {} };

async function cloudLine(line, id) {
  const [ai, workspace] = await Promise.all([api('GET', '/ai'), id ? api('GET', `/workspaces/${id}`) : null]);
  // With no workspace on screen the words are about the whole installation.
  const where = whereOf(ai, id ? workspace.settings : { localOnly: false });
  const { to } = where.cloud;
  line.textContent = !where.cloud.on ? ''
    : where.kept && where.cloud.far ? 'This workspace is answered without the cloud, by the AI model on another computer.'
    : where.kept ? here('This workspace is answered on this computer only.')
    : where.values ? here(`Cloud AI is on: ${to}. Questions, schema details and sample values leave this computer.`)
    : here(`Cloud AI is on: ${to}. Questions and schema details leave this computer.`);
  line.hidden = !line.textContent;
}

