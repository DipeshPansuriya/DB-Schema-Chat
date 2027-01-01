// Rename and pin: ask() in chat.js calls chatTools() once the chat head is drawn, and what it returns after each change of the open chat.
function chatTools({ id, head, pick, fresh, past, current }) {
  let chats = past;
  let naming = null; // the chat whose name is being typed
  let busy = false;
  let reads = 0;
  const note = el('p', { className: 'muted chat-note', role: 'status' });
  const rename = button('Rename', 'small', null, () => open());
  const pin = button('Pin', 'small', null, () => togglePin());
  const name = el('input', { maxLength: 80, ariaLabel: 'Chat name', autocomplete: 'off' });
  const nameForm = el('form', { className: 'chat-name', hidden: true, noValidate: true }, name,
    el('button', { className: 'primary small' }, 'Save'), button('Cancel', 'small', null, () => close(true)));
  const openChat = () => chats.find(c => c.id === current());

  // Draws the list and the two buttons from what is known.
  const draw = () => {
    const cid = current();
    const option = c => el('option', { value: String(c.id) }, c.title);
    const pinned = chats.filter(c => c.pinned);
    pick.replaceChildren(el('option', { value: '' }, 'Earlier chats'),
      ...(pinned.length ? [el('optgroup', { label: 'Pinned' }, ...pinned.map(option))] : []),
      ...chats.filter(c => !c.pinned).map(option));
    pick.value = openChat() ? String(cid) : '';
    rename.disabled = pin.disabled = !cid;
    pin.textContent = openChat()?.pinned ? 'Unpin' : 'Pin';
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
    naming = null;
    nameForm.hidden = true;
    pick.hidden = false;
    note.textContent = '';
    if (back) rename.focus();
  }
  function open() {
    naming = current();
    name.value = openChat()?.title ?? '';
    note.textContent = '';
    pick.hidden = true;
    nameForm.hidden = false;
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
      draw();
      await read();
    });
  });
  nameForm.addEventListener('keydown', event => {
    if (event.key === 'Escape') { event.preventDefault(); close(true); }
  });
  function togglePin() {
    const cid = current();
    change(async () => {
      const saved = await api('PUT', `/workspaces/${id}/conversations/${cid}`, { pinned: !openChat()?.pinned });
      chats = chats.map(c => (c.id === cid ? saved : c));
      draw();
      // The server knows the order.
      await read();
    });
  }

  pick.after(nameForm);
  head.insertBefore(el('span', { className: 'chat-tools' }, rename, pin), fresh);
  head.append(note);
  function changed() {
    // Another chat is open now: what was being typed or said was about the one before.
    if (naming !== null && naming !== current()) close(false);
    if (naming === null) note.textContent = '';
    draw();
    // A new chat is not in the list yet.
    if (current() && !openChat()) read();
  }
  draw();
  return changed;
}
