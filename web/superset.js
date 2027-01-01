// ---- open in Superset ----
// A link to a Superset the person already runs (PLAN.md 16.9). The app calls nothing there.
const longestSupersetLink = 4000;

// The stored address, or null. The server checks it on save; it is checked again here, so that an older or edited store
// can never make a link of another kind.
function supersetAddress(text) {
  const plain = /^(https:\/\/[A-Za-z0-9.-]+|http:\/\/(localhost|127\.0\.0\.1))(:[0-9]+)?(\/[A-Za-z0-9._~-]+)*\/?$/;
  if (typeof text !== 'string' || text.length > 200 || !plain.test(text) || /\/\.\.?(\/|$)/.test(text)) return null;
  try { return new URL(text); } catch { return null; }
}

// `{href, copy}` for the checked SQL, or null when the setting is off. A link too long for a server to take is not made:
// `copy` then says that the SQL has to be pasted into SQL Lab.
function supersetLink(settings, sql) {
  const url = supersetAddress(settings?.supersetUrl);
  const number = settings?.supersetDatabaseId;
  if (!url || !Number.isInteger(number) || number < 1 || number > 2147483647 || typeof sql !== 'string' || !sql) return null;
  url.pathname = `${url.pathname.replace(/\/$/, '')}/sqllab/`;
  const lab = url.href;
  url.searchParams.set('dbid', String(number));
  url.searchParams.set('sql', sql);
  if (typeof settings.supersetSchema === 'string' && settings.supersetSchema) url.searchParams.set('schema', settings.supersetSchema);
  // A space as %20, which every reader of an address understands. A "+" of the SQL is %2B already.
  url.search = url.search.replaceAll('+', '%20');
  return url.href.length > longestSupersetLink ? { href: lab, copy: true } : { href: url.href, copy: false };
}

// The link for the checked SQL with the line beside it, or null. Never in public mode.
function supersetButton(settings, sql) {
  const link = !hosted && supersetLink(settings, sql);
  if (!link) return null;
  const said = el('span', { className: 'muted', role: 'status' });
  const open = el('a', { href: link.href, target: '_blank', rel: 'noopener noreferrer' }, link.copy ? 'Copy SQL and open SQL Lab' : 'Open in Superset');
  // Where the checked SQL is shown to be copied by hand. "Copy" under "Show SQL" holds another text, so it is not named.
  const box = link.copy && el('textarea', { readOnly: true, hidden: true, rows: 6, value: sql, ariaLabel: 'Checked SQL' });
  if (link.copy) open.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(sql);
      said.replaceChildren('Copied. Paste it into SQL Lab.');
      box.hidden = true;
    } catch {
      said.replaceChildren('Copying did not work. Select this text and copy it.');
      box.hidden = false;
    }
  });
  // A long link carries no SQL, so only a link that does says where its text can stay.
  const kept = link.copy ? '' : " The SQL is put into the link's address, so it can stay in your browser history and in that Superset server's logs.";
  return el('p', { className: 'superset' }, open, ' ',
    el('span', { className: 'muted' }, `Runs under your Superset rights, without this app's check.${kept}`), ' ', said, box);
}

// The place of the link under one answer. It is hidden while the SQL box holds another text than the link was made for.
function supersetSlot(settings) {
  const node = el('div', { className: 'superset-slot' });
  let made; // the text of the box the link belongs to
  let now; // the text of the box
  const follow = () => { node.hidden = now !== made; };
  return {
    node,
    // `sql` is the checked text, `text` what the box held for it.
    put(sql, text) {
      const link = supersetButton(settings, sql);
      node.replaceChildren(...(link ? [link] : []));
      made = text;
      follow();
    },
    typed(text) {
      now = text;
      follow();
    },
  };
}

// The card of Settings, not there in public mode, and what a save takes from it.
function supersetCard(settings) {
  const [urlRow, url] = field('Superset address', { value: settings.supersetUrl ?? '', spellcheck: false, autocomplete: 'off' },
    'https://, or http:// for localhost only.');
  const [numberRow, number] = field('Database number in Superset',
    { type: 'number', min: 1, max: 2147483647, value: settings.supersetDatabaseId ?? '' });
  const [schemaRow, schema] = field('Schema (optional)', { maxLength: 128, value: settings.supersetSchema ?? '' });
  const read = () => hosted
    ? { supersetUrl: '', supersetDatabaseId: null, supersetSchema: '' }
    : { supersetUrl: url.value.trim(), supersetDatabaseId: String(number.value) === '' ? null : Number(number.value), supersetSchema: schema.value.trim() };
  const shown = !hosted && card('Superset',
    el('p', {}, 'Your database must be added in your Superset first. ',
      'In Superset, open Datasets and choose your database in the Database filter. The page address then shows value:1 (or another number). That is the number to type here.'),
    el('p', {}, 'If Superset says the database could not be found, the number is wrong.'),
    el('p', { className: 'muted' }, "The SQL runs in Superset under your Superset sign-in and rights. This app's check does not apply there. The SQL text is put into the link's address, so it can stay in your browser history and in that Superset server's logs."),
    urlRow, numberRow, schemaRow);
  return { card: shown || null, read };
}
// ---- end of open in Superset ----
