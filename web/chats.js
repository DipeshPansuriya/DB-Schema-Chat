// The chat list, with rename and pin on each row: ask() in chat.js calls chatTools() once the screen is drawn, and what
// it returns after each change of the open chat. `open(number)` opens a chat, `heading` is the title of the conversation.
function chatTools({ id, side, fresh, heading, past, current, open }) {
  let chats = past;
  let naming = null; // the chat whose name is being typed
  let busy = false;
  let reads = 0;
  const box = el('div', {});
  const note = el('p', { className: 'muted chat-note', role: 'status' });
  const name = el('input', { maxLength: 80, ariaLabel: 'Chat name', autocomplete: 'off' });
  const nameForm = el('form', { className: 'chat-name', noValidate: true }, name,
    el('button', { className: 'primary small' }, 'Save'), button('Cancel', 'small', null, () => close(true)));
  const find = (cid, kind) => box.querySelector(`[data-key="${cid} ${kind}"]`);

  const keyed = (node, cid, kind) => {
    node.dataset.key = `${cid} ${kind}`;
    return node;
  };
  const row = c => {
    const now = c.id === current();
    if (c.id === naming) return el('li', { className: 'naming' }, nameForm);
    const link = keyed(el('button', { type: 'button', className: 'chat-open', title: c.title }, c.title), c.id, 'open');
    if (now) link.setAttribute('aria-current', 'true');
    link.addEventListener('click', () => open(c.id));
    const rename = keyed(button('', 'ghost iconbtn', 'edit', () => openName(c.id)), c.id, 'rename');
    rename.title = 'Rename';
    rename.setAttribute('aria-label', `Rename chat: ${c.title}`);
    const pin = keyed(button('', 'ghost iconbtn', 'pin', () => togglePin(c.id)), c.id, 'pin');
    pin.title = c.pinned ? 'Unpin' : 'Pin';
    pin.setAttribute('aria-label', `Pin chat: ${c.title}`);
    pin.setAttribute('aria-pressed', String(!!c.pinned));
    return el('li', { className: now ? 'now' : '' }, link, rename, pin);
  };
  const group = (label, list) => (list.length ? [el('h2', {}, label), el('ul', {}, ...list.map(row))] : []);

  // Draws the list and the title from what is known. The keyboard stays where it was.
  const draw = () => {
    const at = box.contains(document.activeElement) ? document.activeElement : null;
    const pinned = chats.filter(c => c.pinned);
    box.replaceChildren(...group('Pinned', pinned), ...group('Recent', chats.filter(c => !c.pinned)),
      ...(chats.length ? [] : [el('p', { className: 'muted small' }, 'No earlier chats.')]));
    if (at) (nameForm.contains(at) ? at : box.querySelector(`[data-key="${at.dataset.key}"]`))?.focus();
    heading.textContent = chats.find(c => c.id === current())?.title ?? 'New chat';
  };
  // A slower, older answer does not replace a newer one.
  const read = async () => {
    const mine = ++reads;
    const list = await api('GET', `/workspaces/${id}/conversations`).catch(() => null);
    if (list && mine === reads) {
      chats = list;
      draw();
    }
  };

  function close(back) {
    const cid = naming;
    naming = null;
    note.textContent = '';
    draw();
    const rename = find(cid, 'rename');
    if (back && rename) rename.focus();
  }
  function openName(cid) {
    naming = cid;
    name.value = chats.find(c => c.id === cid)?.title ?? '';
    note.textContent = '';
    draw();
    name.focus();
    name.select();
  }
  // One change at a time. The buttons stay on: turning one off would take the keyboard away from it.
  const change = async send => {
    if (busy) return;
    busy = true;
    note.textContent = '';
    try {
      await send();
    } catch (error) {
      note.textContent = error.message;
    } finally {
      busy = false;
    }
  };
  nameForm.addEventListener('submit', event => {
    event.preventDefault();
    const cid = naming;
    const title = name.value.trim();
    if (!title) {
      note.textContent = 'Type a name.';
      name.focus();
      return;
    }
    change(async () => {
      const saved = await api('PUT', `/workspaces/${id}/conversations/${cid}`, { title });
      chats = chats.map(c => (c.id === cid ? saved : c));
      close(true);
      await read();
    });
  });
  nameForm.addEventListener('keydown', event => {
    if (event.key === 'Escape') { event.preventDefault(); close(true); }
  });
  function togglePin(cid) {
    change(async () => {
      const saved = await api('PUT', `/workspaces/${id}/conversations/${cid}`, { pinned: !chats.find(c => c.id === cid)?.pinned });
      chats = chats.map(c => (c.id === cid ? saved : c));
      draw();
      // The server knows the order.
      await read();
    });
  }

  side.append(fresh, box, note);
  function changed() {
    // Another chat is open now: what was being typed or said was about the one before.
    naming = null;
    note.textContent = '';
    draw();
    // A new chat is not in the list yet.
    if (current() && !chats.some(c => c.id === current())) read();
  }
  draw();
  return changed;
}
