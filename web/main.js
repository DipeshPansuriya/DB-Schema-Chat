async function route() {
  // What Home handed to Chat is for this drawing alone: one that fails does not send it later.
  const handed = chatNext.ask;
  chatNext.ask = null;
  // What is left behind is stopped: a chat's rows must not keep the person busy.
  stopQuietRun();
  const [, page, id, tab] = location.hash.split('?')[0].split('/');
  // A fresh container per route: a slow screen that was left behind cannot draw into the new one.
  const view = el('div', { className: 'page' });
  main.replaceChildren(view);
  editState.unsaved = null;
  shownHash = location.hash;
  // This only picks the screen: the server checks every call.
  const signedOut = page === 'login';
  side.hidden = cloudSlot.hidden = signedOut;
  document.body.classList.toggle('signed-out', signedOut);
  // Without the key no call can succeed: nothing is asked.
  if (!signedOut && !('dbsc-key' in localStorage)) { location.hash = '#/login'; return; }
  try {
    // The sign-in screen asks for itself.
    if (!signedOut && !modeKnown) await readMode().catch(() => {});
    if (!signedOut) view.append(shortDemoNotice() || '');
    if (signedOut) {
      document.title = 'Sign in - DB Schema Chat';
      return await login(view);
    }
    const inWorkspace = page === 'w' && /^\d+$/.test(id) && Object.hasOwn(tabs, tab);
    const me = await topBar(inWorkspace ? id : null, inWorkspace ? tab : null, page);
    document.title = `${inWorkspace ? tabs[tab][0] : page === 'admin' ? 'Admin' : page === 'settings' ? 'Settings' : 'Home'} - DB Schema Chat`;
    if (inWorkspace) await tabs[tab][2](view, id, handed);
    else if (page === 'settings') {
      view.classList.add('rest');
      view.append(head('Settings'), el('div', { className: 'tiles' }, appearanceCard(), accountCard(me)));
    }
    else if (page !== 'admin') await workspaces(view);
    else if (id === 'deleted' && /^\d+$/.test(tab)) await deletedQueries(view, tab);
    else await admin(view, me);
    sayNews(view);
  } catch (error) {
    view.append(formError(error));
  }
}

// The address of the screen that is drawn: where a person who chooses to stay is put back.
let shownHash = location.hash;
window.addEventListener('hashchange', () => {
  if (editState.unsaved) {
    if (location.hash === shownHash) return;
    // A sign-in that has ended leaves without asking.
    if (location.hash !== '#/login' && !mayLeave()) {
      location.hash = shownHash;
      return;
    }
  }
  route();
});
window.addEventListener('beforeunload', event => { if (editState.unsaved?.()) event.preventDefault(); });
// Signing out in another tab removes the key: this tab leaves its screen too.
window.addEventListener('storage', event => { if (event.key === 'dbsc-key' && !event.newValue) location.hash = '#/login'; });
document.querySelector('.skip').addEventListener('click', event => { event.preventDefault(); main.focus(); });
route();
