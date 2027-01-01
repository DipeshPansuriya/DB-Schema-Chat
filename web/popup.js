// ---- popup parts ----
// Three parts the screens share. Words go in as text, positions are set from script: no style is written on an element.
//
// info(text) -> span: a round "!" button with a short explanation behind it. `text` is a string or a list of
//   paragraphs. Append it after the words it explains (not inside a label). Escape or a press outside closes it.
//     head.append(info('A description helps the app pick the right table.'));
//
// editPopup({ title, body, save, changed, saveLabel, extra, opener }) -> Promise: a dialog to add or change something.
//   body: a node or a list of nodes (the fields). save: may be async; a thrown error keeps the dialog open and shows
//   it. changed: () => true when closing would lose something. saveLabel: 'Save'. extra: [{ label, save }], more
//   buttons that work like Save. opener: gets the focus back; the focused element when not given. The promise gives the
//   label of the button that saved, or null when closed without saving. Draw the screen again after it, not in save.
//     const [row, name] = field('Name', { value });
//     if (await editPopup({ title: 'Change the name', body: row, save: () => api('PUT', path, { name: name.value }),
//       changed: () => name.value !== value })) toast('Saved.');
//
// toast(text, undo) -> element: a short message at the bottom, with "Undo" when `undo` (may be async) is given.
//     toast('Column hidden.', () => api('PUT', path, before));

// Where the box of info() goes: under the button, or over it when there is no room, and inside the window.
function popPlace(anchor, size, view) {
  const gap = 6;
  const edge = 8;
  const left = Math.max(edge, Math.min(anchor.left, view.width - size.width - edge));
  const below = anchor.bottom + gap;
  const over = anchor.top - size.height - gap;
  const fits = below + size.height <= view.height - edge;
  return [left, fits ? below : over >= edge ? over : Math.max(edge, view.height - size.height - edge)];
}

function info(text) {
  const pop = el('span', { className: 'info-pop', popover: 'auto' }, ...[text].flat().map(part => el('span', {}, part)));
  const opener = el('button', { type: 'button', className: 'info-button', ariaLabel: 'More about this' }, '!');
  // The browser opens and closes it: Escape, a press outside and a second press.
  opener.popoverTargetElement = pop;
  opener.setAttribute('aria-expanded', 'false');
  // The button may stand on something that is pressed as a whole.
  opener.addEventListener('click', event => event.stopPropagation());
  const place = () => {
    const [left, top] = popPlace(opener.getBoundingClientRect(), pop.getBoundingClientRect(),
      { width: window.innerWidth, height: window.innerHeight });
    pop.style.left = `${left}px`;
    pop.style.top = `${top}px`;
  };
  pop.addEventListener('toggle', event => {
    const open = event.newState === 'open';
    opener.setAttribute('aria-expanded', String(open));
    const listen = open ? 'addEventListener' : 'removeEventListener';
    window[listen]('resize', place);
    window[listen]('scroll', place, true);
    if (open) place();
  });
  // Inside the same parent as the button, so that in a dialog it is part of the dialog.
  return el('span', { className: 'info-tip' }, opener, pop);
}

// The one message on the screen.
const toastState = { node: null, timer: 0 };

function toast(text, undo) {
  toastState.node?.remove();
  clearTimeout(toastState.timer);
  const words = el('span', {});
  const node = el('div', { className: 'toast', role: 'status' }, words);
  const gone = () => { clearTimeout(toastState.timer); node.remove(); };
  const wait = () => { clearTimeout(toastState.timer); toastState.timer = setTimeout(gone, 8000); };
  if (undo) {
    node.append(button('Undo', 'small', null, () => {
      gone();
      new Promise(done => done(undo())).catch(error => toast(error.message));
    }));
  }
  // It stays while the pointer or the keyboard is on it.
  for (const type of ['pointerenter', 'focusin']) node.addEventListener(type, () => clearTimeout(toastState.timer));
  for (const type of ['pointerleave', 'focusout']) node.addEventListener(type, wait);
  toastState.node = node;
  // A modal dialog makes the rest of the page dead: the message goes inside it, and moves out when it closes.
  const dialog = [...document.querySelectorAll('dialog:modal')].pop();
  dialog?.addEventListener('close', () => { if (dialog.contains(node)) document.body.append(node); }, { once: true });
  (dialog ?? document.body).append(node);
  // Filled after it is on the page, so that a screen reader says it.
  setTimeout(() => { words.textContent = text; });
  wait();
  return node;
}

let popupCount = 0;

function editPopup({ title, body, save, changed = () => false, saveLabel = 'Save', extra = [], opener = document.activeElement }) {
  return new Promise(resolve => {
    const id = `popup-title-${++popupCount}`;
    const box = el('dialog', { className: 'edit-popup' });
    box.setAttribute('aria-labelledby', id);
    let saving = false;
    let done = false;
    // Leaving the screen asks too, as for the other changes that are not saved.
    const before = editState.unsaved;
    const unsaved = () => before?.() || (!done && !saving && changed());
    const finish = result => {
      if (done) return;
      done = true;
      if (editState.unsaved === unsaved) editState.unsaved = before;
      if (toastState.node && box.contains(toastState.node)) document.body.append(toastState.node);
      box.close();
      box.remove();
      if (opener?.isConnected) opener.focus();
      resolve(result);
    };
    const leave = () => {
      if (saving || (changed() && !confirm('Close without saving? Your changes are lost.'))) return;
      finish(null);
    };
    const status = el('div', { role: 'status', className: 'status' });
    const cross = button('', 'ghost popup-x', 'close', leave);
    cross.ariaLabel = 'Close';
    const run = async (label, work) => {
      if (saving) return;
      saving = true;
      for (const node of buttons) node.disabled = true;
      status.replaceChildren(el('span', { className: 'spinner', ariaHidden: 'true' }), 'Saving...');
      try {
        await work();
        finish(label);
      } catch (error) {
        status.replaceChildren(formError(error));
      } finally {
        saving = false;
        for (const node of buttons) node.disabled = false;
      }
    };
    const main = el('button', { type: 'submit', className: 'primary' }, saveLabel);
    const others = extra.map(one => button(one.label, '', null, () => run(one.label, one.save)));
    const buttons = [cross, button('Cancel', '', null, leave), ...others, main];
    const fields = el('div', { className: 'popup-body' }, ...[body].flat());
    const form = el('form', {}, fields,
      el('div', { className: 'popup-foot' }, status, ...buttons.slice(1)));
    form.addEventListener('submit', event => {
      event.preventDefault();
      run(saveLabel, save);
    });
    box.append(el('div', { className: 'popup-head' }, el('h2', { id }, title), cross), form);
    // Escape is taken here: the browser's own close cannot be held back twice in a row. An open info box goes first.
    box.addEventListener('keydown', event => {
      if (event.key !== 'Escape' || box.querySelector(':popover-open')) return;
      event.preventDefault();
      leave();
    });
    // The back gesture of a phone. A file field sends "cancel" too, which is not ours.
    box.addEventListener('cancel', event => {
      if (event.target !== box) return;
      event.preventDefault();
      leave();
    });
    box.addEventListener('close', () => finish(null));
    editState.unsaved = unsaved;
    // On the screen that is shown, so that it goes when the screen goes.
    (document.querySelector('#view > .page') ?? document.body).append(box);
    box.showModal();
    (fields.querySelector('input:not([type=hidden]), select, textarea') ?? main).focus();
  });
}
// ---- end of popup parts ----
