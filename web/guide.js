// First steps and the sample: workspaces() in workspaces.js calls firstSteps(); what it returns goes above the list.

// ---- first steps state ----
// Done or not for each step, read from what the app holds now; nothing of it is stored.
async function guideDone(list, get) {
  const ready = list.filter(w => hasSchema(w) && !w.unread);
  let asked = false;
  let saved = false;
  for (const { id } of list.filter(hasSchema)) {
    asked ||= (await get(`/workspaces/${id}/conversations`)).length > 0;
    saved ||= (await get(`/workspaces/${id}/examples`)).length > 0;
    if (asked && saved) break;
  }
  return [list.length > 0, ready.length > 0, asked, saved];
}
// ---- end of first steps state ----

// One press makes the sample workspace and opens its Chat.
function guideSample() {
  const status = el('div', { role: 'status' });
  const make = button('Try the sample shop', 'small', 'plus', async () => {
    make.disabled = true;
    status.replaceChildren();
    try {
      const { id } = await api('POST', '/workspaces/sample');
      location.hash = `#/w/${id}/ask`;
    } catch (error) {
      status.replaceChildren(formError(error));
      make.disabled = false;
    }
  });
  return el('div', { className: 'guide-sample' }, make,
    el('p', { className: 'muted' }, 'Tables and descriptions only, no rows. The SQL is written but not run.'), status);
}

function guideCard(list, done) {
  // A demo has one workspace made ready, and the steps point to it.
  const demo = hosted ? list.find(w => w.name === 'Shop demo') : undefined;
  const ready = demo ?? list.find(w => hasSchema(w) && !w.unread);
  const open = (w, tab) => w && `#/w/${w.id}/${tab}`;
  const steps = [
    [hosted ? 'Open Shop demo' : 'Make a workspace, or try the sample shop', open(demo, 'ask'), !!demo],
    ['Connect a database or add a schema file', open(list.find(w => !hasSchema(w) || w.unread), 'connect')],
    ['Ask a question', open(ready, 'ask')],
    ['Check an answer and press This is correct', open(ready, 'ask')],
  ];
  const items = steps.map(([text, href, always], i) => el('li', { className: done[i] ? 'done' : '' },
    el('span', { className: 'tick', ariaHidden: 'true' }, done[i] && icon('check')),
    el('span', { className: 'guide-read' }, done[i] ? 'Done: ' : 'To do: '),
    href && (always || !done[i]) ? el('a', { href }, text) : el('span', {}, text)));
  return el('details', { className: 'card', open: true },
    el('summary', {}, `First steps (${done.filter(Boolean).length} of ${done.length} done)`),
    el('ol', {}, ...items),
    hosted ? null : guideSample());
}

function firstSteps({ list }) {
  // Nothing is shown until the state is known, and nothing when it cannot be read.
  const node = el('div', { className: 'first-steps', hidden: true });
  guideDone(list, path => api('GET', path)).then(done => {
    if (done.every(Boolean)) return;
    node.append(guideCard(list, done));
    node.hidden = false;
  }).catch(() => {});
  return node;
}
