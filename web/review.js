// The kind of source behind a description: of a table, a column or a glossary word.
// `file` is kept for a text read from a file; older documents have none.
function sourceLabel(origin, meaning, workspace, file) {
  if (!meaning) return 'No description yet';
  if (origin === 'user') return 'You typed this';
  if (file) return `From the file ${file}`;
  if (!origin) return workspace.schemaSource === 'file' ? 'Comment in the schema file' : 'Comment in the database';
  return 'From an uploaded file';
}

function joinLabel(origin, file) {
  const kind = origin === 'fk' ? 'Set in the database' : origin === 'diagram' || origin === 'inferred' ? 'Guess from a diagram' : null;
  if (kind) return file ? `${kind}, from the file ${file}` : kind;
  if (origin === 'user') return 'You typed this';
  return file ? `From the file ${file}` : 'From an uploaded file';
}

// Changes on a screen that are not saved. The screen that has them sets the check; `route` takes it away.
const editState = { unsaved: null };
const mayLeave = () => !editState.unsaved?.() || confirm('You have changes that are not saved. Leave without saving?');

// New tables of a connected database, read from the knowledge screen. The result is said above the screen drawn anew.
function readDatabaseAgain(id) {
  const status = el('div', { role: 'status' });
  const read = button('Read the database again', 'small', null, async () => {
    if (!mayLeave()) return;
    read.disabled = true;
    status.replaceChildren(el('span', { className: 'spinner', ariaHidden: 'true' }), 'Working...');
    try {
      const summary = await api('POST', `/workspaces/${id}/introspect`);
      newsState.text = [`${summary.tables} tables and ${summary.joins} joins read.`, changes(summary.differences)];
      await route();
    } catch (error) {
      status.replaceChildren(formError(error));
      read.disabled = false;
    }
  });
  return card('New tables in the database?', el('div', { className: 'actions' }, read, status));
}

// The short word for a source, for narrow places; sourceLabel says it in full.
function tableSource(origin, meaning, workspace, file) {
  if (!meaning) return 'Nothing yet';
  if (origin === 'user') return 'You typed it';
  if (file) return file;
  if (!origin) return workspace.schemaSource === 'file' ? 'Schema file comment' : 'Database comment';
  return 'Uploaded file';
}

// ---- your tables ----
// Every table is a card; the picked one is open beside the cards, on a phone in a sheet over them. Each change is
// saved at once and can be taken back.
const leftOutNote = () => el('p', { className: 'muted' }, '"Do not use" keeps a table or column out of questions in this workspace. It does not cover database views that read it, and it does not change what the database account can read. To protect data, do not grant it to that account.');
const savedNote = 'Saved. The next question uses it.';
const yourTablesMany = 12; // more than this, and a card shows no column rows

// Line icons of this screen (24x24, stroke), path data only.
const yourTablesIcons = {
  key: 'M8 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8M12 12h9M18 12v4M21 12v3',
  link: 'M10 14a4 4 0 0 0 6 .4l3-3a4 4 0 0 0-5.7-5.7l-1.5 1.5M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.7 5.7l1.5-1.5',
  number: 'M9 4L7 20M17 4l-2 16M4 9h16M3.5 15h16',
  date: 'M4 6h16v14H4zM4 10h16M8 3v5M16 3v5',
  text: 'M5 7V5h14v2M12 5v14M9 19h6',
  table: 'M4 5h16v14H4zM4 10h16M10 10v9',
  pen: 'M4 20l1-4L16 5l3 3L8 19zM14 7l3 3',
  map: 'M4 4h6v5H4zM14 15h6v5h-6zM7 9v8h7',
  words: 'M4 5h16v11H9l-5 4zM8 9h8M8 12h5',
};
function yourTablesIcon(name, kind = '') {
  const path = resultsSvg('path', { d: yourTablesIcons[name] });
  return resultsSvg('svg', { viewBox: '0 0 24 24', class: `icon ${kind}`, 'aria-hidden': 'true' }, path);
}

// ---- team words ----
// The words to store from the rows of the popup: `was` is the stored word, if any. An emptied or removed one is left out.
const knowledgeWords = rows => rows.flatMap(({ was, term, meaning, removed }) => {
  const word = term.trim();
  if (removed || !word) return [];
  if (was && was.term === word && was.meaning === meaning) return [was];
  return [{ ...was, term: word, meaning, origin: 'user' }];
});
// ---- end of team words ----

async function review(view, id) {
  const own = api('GET', `/workspaces/${id}`);
  const [{ version, doc: first }, saved, workspace] = await Promise.all(
    [api('GET', `/workspaces/${id}/knowledge`), connectionOf(id, own), own]);
  let current = version;
  let doc = first;
  const addFile = () => fromFile(workspace) && takesSchemaFile()
    && el('p', {}, el('a', { href: `#/w/${id}/connect` }, 'Add tables from a file'));
  const news = () => saved && workspace.hasConnection && readDatabaseAgain(id);
  if (!doc.tables.length) {
    view.append(head(titleRow('Your tables', workspace)), notRead(saved) || '', news() || '', addFile() || '',
      el('p', { className: 'empty' }, 'No tables yet. ',
        !saved && el('a', { href: `#/w/${id}/connect` }, takesSchemaFile() ? 'Add your database or a schema file first.' : 'Add your database first.')));
    return;
  }

  // ---- saving ----
  // One request at a time: each change is made to what the one before it stored.
  let queue = Promise.resolve();
  const send = wanted => {
    const done = queue.then(async () => {
      const next = wanted();
      try {
        current = (await api('PUT', `/workspaces/${id}/knowledge`, { version: current, doc: next })).version;
      } catch (error) {
        // What was typed stays on the screen; only the person can say what to do with it.
        throw error.code === 'STALE' ? new Error(changedOnScreen) : error;
      }
      doc = next;
    });
    queue = done.catch(() => {});
    return done;
  };
  // Saves `change`, made to a copy of the document, and gives back how to undo it.
  const commit = async change => {
    let before;
    await send(() => {
      before = doc;
      const next = structuredClone(doc);
      change(next);
      return next;
    });
    return async () => {
      await send(() => before);
      draw();
    };
  };

  const many = doc.tables.length > yourTablesMany;
  const severalSchemas = new Set(doc.tables.map(t => t.schema)).size > 1;
  const nameOf = t => (severalSchemas && t.schema ? `${t.schema}.${t.name}` : t.name);
  const phone = matchMedia('(max-width: 60rem)');
  let groups = [];
  let cards = [];
  // First open: the table with the most links.
  const most = tableMapStart(tableMapData(doc));
  let picked = Math.max(0, doc.tables.findIndex(t => t.schema === most.schema && t.name === most.name));
  let onlyBare = false;
  let problem = null; // why the last press on a link did not save
  let busy = false;
  let redrawAll = null; // the dialog of all links, while it is open

  const pen = (label, key, press) => {
    const node = button('', 'ghost yt-pen', null, event => { event.stopPropagation(); press(); });
    node.append(yourTablesIcon('pen'));
    node.ariaLabel = label;
    node.title = label;
    node.dataset.f = key;
    return node;
  };
  const add = (key, press) => {
    const node = button('Add a description', 'yt-add small', 'plus', event => { event.stopPropagation(); press(); });
    node.dataset.f = key;
    return node;
  };
  const columnsLinked = t => new Set(groups.filter(g => g.from.table === t && !g.excluded).flatMap(g => g.pairs.map(p => p.from)));
  const columnIcon = (c, linked) => {
    const kind = columnKind(c, linked.has(c.name));
    const words = { key: 'Key', link: 'Links to another table', date: 'Date', number: 'Number', text: 'Text' }[kind];
    const node = el('span', { className: 'yt-kind', title: words }, yourTablesIcon(kind, `yt-k-${kind}`), el('span', { className: 'sr' }, words));
    return node;
  };
  const chip = link => el('span', {
    className: `yt-chip${link.group.excluded ? ' off' : link.group.proof === 'guess' ? ' guess' : ''}`,
    title: linkSentence(link, nameOf),
  }, linkChip(link, nameOf));

  // ---- one change each ----
  const saidAfter = (undo, text = savedNote) => {
    draw();
    toast(text, undo);
  };
  const popup = async (options, change, changed) => {
    let undo = null;
    const label = await editPopup({
      ...options,
      changed,
      save: async () => { if (changed()) undo = await commit(change); },
      extra: (options.extra ?? []).map(name => ({ label: name, save: async () => { if (changed()) undo = await commit(change); } })),
    });
    if (label && undo) saidAfter(undo);
    return label;
  };
  const useRow = (label, excluded) => {
    const [row, input] = check(label, excluded);
    return [el('div', {}, el('div', { className: 'yt-use' }, row, info(leftOutNote())),
      el('p', { className: 'muted small' }, 'Keeps it out of questions here. It does not protect the data.')), input];
  };

  async function editTable(at) {
    const t = doc.tables[at];
    const [meaningRow, meaning] = field(`What is in ${nameOf(t)}?`, { tag: 'textarea', rows: 2, value: t.meaning, placeholder: 'Example: one row per order line' });
    const [usageRow, usage] = field('What is it used for? (optional)', { value: t.usage ?? '', placeholder: 'Example: sales reports by city' });
    const [excludedRow, excluded] = useRow('Do not use this table in questions', t.excluded);
    const after = [...doc.tables.keys()].map(i => (at + 1 + i) % doc.tables.length).find(i => i !== at && !doc.tables[i].meaning);
    const next = 'Save and do the next one';
    const typed = () => meaning.value !== t.meaning || usage.value !== (t.usage ?? '');
    const label = await popup({
      title: nameOf(t),
      body: [el('p', { className: 'muted small' }, `${t.columns.length} columns · ${sourceLabel(t.origin, t.meaning, workspace, t.file)}`), meaningRow, usageRow, excludedRow],
      extra: after === undefined ? [] : [next],
    }, changed => {
      const target = changed.tables[at];
      if (typed()) Object.assign(target, { meaning: meaning.value, usage: usage.value, origin: 'user' });
      target.excluded = excluded.checked;
    }, () => typed() || excluded.checked !== !!t.excluded);
    if (label !== next) return;
    select(after, false);
    await editTable(after);
  }

  function editColumn(at, ci) {
    const t = doc.tables[at];
    const c = t.columns[ci];
    const [meaningRow, meaning] = field('What is in this column?', { tag: 'textarea', rows: 2, value: c.meaning, placeholder: 'Say it in a few words' });
    const [excludedRow, excluded] = useRow('Do not use this column in questions', c.excluded);
    const values = Object.entries(c.values ?? {});
    return popup({
      title: `${nameOf(t)} . ${c.name}`,
      body: [el('p', { className: 'muted small' }, `${c.pk ? `${c.type}, key` : c.type} · ${sourceLabel(c.origin, c.meaning, workspace, c.file)}`), meaningRow,
        values.length ? el('p', { className: 'small' }, `Values: ${values.map(([k, v]) => `${k} = ${v}`).join(', ')}`) : '',
        excludedRow],
    }, changed => {
      const target = changed.tables[at].columns[ci];
      if (meaning.value !== c.meaning) Object.assign(target, { meaning: meaning.value, origin: 'user' });
      target.excluded = excluded.checked;
    }, () => meaning.value !== c.meaning || excluded.checked !== !!c.excluded);
  }

  function editWords() {
    const list = el('div', {});
    const rows = [];
    const addButton = button('Add a word', '', 'plus', () => addRow(null).focus());
    function addRow(term) {
      const [termRow, name] = field('Word', { value: term?.term ?? '' });
      const [meaningRow, meaning] = field('Meaning', { value: term?.meaning ?? '' });
      const row = { was: term, removed: false, get term() { return name.value; }, get meaning() { return meaning.value; } };
      const drop = button('Remove', 'small', null, () => {
        row.removed = true;
        group.remove();
        addButton.focus();
      });
      drop.ariaLabel = `Remove the word ${term?.term || 'just added'}`;
      const group = el('fieldset', { className: 'yt-term' }, termRow, meaningRow, drop,
        term && el('small', { className: 'source' }, sourceLabel(term.origin, term.meaning, workspace, term.file)));
      rows.push(row);
      list.append(group);
      return name;
    }
    doc.glossary.forEach(addRow);
    if (!rows.length) addRow(null);
    const was = JSON.stringify(doc.glossary);
    const changed = () => JSON.stringify(knowledgeWords(rows)) !== was;
    return popup({
      title: 'Team words',
      body: [el('p', { className: 'muted' }, 'Words your team uses, and what they mean in this data.'), list, addButton],
    }, next => { next.glossary = knowledgeWords(rows); }, changed);
  }

  function editAbout() {
    const [row, description] = field('About this database', { tag: 'textarea', rows: 5, value: doc.description });
    const was = doc.description;
    return popup({ title: 'About this database', body: [row, news() || '', addFile() || ''] },
      next => { next.description = description.value; }, () => description.value !== was);
  }

  // A press on a link button: saved at once, with Undo.
  async function act(change, text) {
    if (busy) return;
    busy = true;
    for (const node of view.querySelectorAll('.yt-act')) node.disabled = true;
    problem = null;
    try {
      saidAfter(await commit(change), text);
    } catch (error) {
      problem = error;
      draw();
    }
    busy = false;
    for (const node of view.querySelectorAll('.yt-act')) node.disabled = false;
  }

  // ---- one link ----
  function linkRow(link, key) {
    const { group } = link;
    const joins = group.joins.map(at => doc.joins[at]);
    const [join] = joins;
    const mark = (label, values, text) => {
      const node = button(label, 'small yt-act', null, () => act(next => {
        for (const at of group.joins) Object.assign(next.joins[at], values);
      }, text));
      node.dataset.f = `${key}:${label}`;
      return node;
    };
    const remove = join.origin !== 'fk' && button('Remove', 'small yt-act', null, () => act(doc => {
      doc.joins = doc.joins.filter((_, at) => !group.joins.includes(at));
    }, 'The link is removed.'));
    const files = [...new Set(joins.map(j => j.file).filter(Boolean))];
    return el('li', { className: `yt-link${group.excluded ? ' off' : ''}`, tabIndex: -1 },
      yourTablesIcon('link', 'yt-link-icon'),
      el('div', {},
        el('strong', {}, linkSentence(link, nameOf)),
        el('div', { className: 'yt-link-line' },
          el('span', {}, ...group.pairs.map(p => el('code', {}, `${nameOf(group.from)}.${p.from} → ${nameOf(group.to)}.${p.to}`))),
          el('span', { className: `yt-chip${group.proof === 'guess' ? ' guess' : ''}`, title: joinLabel(join.origin, join.file) }, linkProof[group.proof]),
          files.length > 0 && el('small', {}, `From the file ${files.join(', ')}`),
          group.excluded && el('span', { className: 'yt-chip guess' }, 'Marked wrong: not used'),
          ...(group.excluded ? [mark('Use it again', { excluded: false }, 'The link is used again.')] : [
            group.proof === 'guess' && mark('Yes it is right', { confirmed: true }, 'Confirmed.'),
            group.proof === 'confirmed' && mark('Not sure', { confirmed: false }, 'The link is a guess again.'),
            mark('This is wrong', { excluded: true }, 'Marked wrong. The next question does not use it.')]),
          remove)));
  }
  const linkRows = (links, key) => el('ul', { className: 'yt-links' }, ...links.map((link, i) => linkRow(link, `${key}:${i}`)));

  // ---- the picture of the picked table's links ----
  function picture(t) {
    const holder = el('div', { className: 'yt-picture' });
    let width = 0;
    let model = null;
    const paint = () => {
      const room = Math.floor(holder.clientWidth);
      if (!room || room === width) return;
      width = room;
      model = linkPicture(groups, t, Math.min(room, 720), nameOf);
      const boxes = model.boxes.map((b, i) => {
        const pressed = () => {
          const at = doc.tables.indexOf(b.table);
          if (at >= 0 && at !== picked) select(at, true);
        };
        const press = b.press && b.side !== 'middle';
        const node = resultsSvg('g', press
          ? { class: 'yt-box', role: 'button', tabindex: 0, 'aria-label': `Open ${b.name}` }
          : { class: `yt-box${b.side === 'middle' ? ' mid' : ''}` },
        resultsSvg('rect', { x: b.x + .5, y: b.y + .5, width: b.w - 1, height: b.h - 1, rx: 8 }),
        resultsLabel(b.x + b.w / 2, b.y + 19, 'middle', b.name, (b.w - 12) * .86),
        ...b.rows.flatMap((row, n) => [
          resultsSvg('path', { d: `M${b.x} ${b.y + 28 + n * 28}h${b.w}` }),
          resultsLabel(b.x + b.w / 2, b.y + 47 + n * 28, 'middle', row, (b.w - 10) * .86)]));
        if (!press) return node;
        node.addEventListener('click', pressed);
        node.addEventListener('keydown', event => {
          if (event.key === 'Enter' || event.key === ' ') {
            event.preventDefault();
            pressed();
            return;
          }
          const to = tableMapMove(model.boxes, i, event.key, model.width >= 440);
          if (to === i) return;
          event.preventDefault();
          boxes[to].focus();
        });
        return node;
      });
      const says = linksOf(groups, t).filter(l => !l.group.excluded).map(l => linkSentence(l, nameOf)).join('. ');
      holder.replaceChildren(resultsSvg('svg', { width: model.width, height: model.height, viewBox: `0 0 ${model.width} ${model.height}`, role: 'group', 'aria-label': `Links of ${nameOf(t)}: ${says}` },
        ...model.lines.map(l => resultsSvg('path', { class: l.guess ? 'yt-edge guess' : 'yt-edge', d: l.d })),
        ...model.marks.map(m => resultsSvg('path', { class: 'yt-edge', d: linkMark(m) })),
        ...boxes,
        ...model.captions.map(c => {
          const words = resultsLabel(c.x, c.y, c.anchor, c.text, model.width / 2 - 8);
          words.setAttribute('class', 'yt-caption');
          return words;
        })));
    };
    new ResizeObserver(() => requestAnimationFrame(paint)).observe(holder);
    return holder;
  }

  // ---- the picked table ----
  function detail() {
    const at = picked;
    const t = doc.tables[at];
    const links = linksOf(groups, t);
    const linked = columnsLinked(t);
    const drawable = links.some(l => !l.group.excluded && l.side !== 'self');
    // A big database: fewer rows here, so that the columns stay in reach.
    const shown = many ? links.slice(0, linkShown) : links;
    const hidden = links.length - shown.length;
    const change = button(t.meaning ? 'Change' : 'Add', '', null, () => editTable(at));
    change.prepend(yourTablesIcon('pen'));
    change.dataset.f = 'change';
    return [
      el('div', { className: 'yt-side-head' },
        el('div', { className: 'yt-row' }, yourTablesIcon('table'), el('h2', {}, nameOf(t)),
          el('span', { className: 'grow' }), t.excluded && el('span', { className: 'yt-chip guess' }, 'Not used in questions'),
          info(['Change its description, or keep it out of questions, with the button beside.', leftOutNote()]), change),
        t.meaning
          ? el('p', {}, t.meaning, el('span', { className: 'muted yt-source' }, sourceLabel(t.origin, t.meaning, workspace, t.file)))
          : el('p', {}, add('add-side', () => editTable(at))),
        t.usage && el('p', { className: 'muted' }, `Used for: ${t.usage}`)),
      el('div', { className: 'yt-scroll', tabIndex: -1 },
        problem && formError(problem),
        el('h3', {}, `Links (${links.length})`, info(['A link says which columns match in two tables. "Many orders → one customer": one customer can have many orders.',
          'Solid line: set in the database or confirmed. Dashed line: a guess. Check a guess.', wrongJoinNote])),
        drawable && picture(t),
        links.length ? linkRows(shown, `join:${at}`) : el('p', { className: 'muted' }, 'No links to other tables.'),
        (hidden > 0 || linkPicture(groups, t, 720, nameOf).more > 0)
          && button(hidden > 0 ? `${hidden} more: see all links` : 'See all links', 'yt-more small', null, () => allLinks()),
        el('h3', {}, `Columns (${t.columns.length})`),
        el('ul', { className: 'yt-columns' }, ...t.columns.map((c, ci) => {
          const values = Object.entries(c.values ?? {});
          return el('li', { className: c.excluded ? 'off' : '' },
            columnIcon(c, linked),
            el('span', { className: 'yt-column-name' }, el('code', {}, c.name), el('small', { title: c.type }, c.type),
              c.excluded && el('span', { className: 'yt-chip guess' }, 'Not used')),
            c.meaning
              ? el('span', { className: 'yt-column-text' }, c.meaning + (values.length ? ` (${values.map(([k, v]) => `${k} = ${v}`).join(', ')})` : ''),
                el('small', { title: sourceLabel(c.origin, c.meaning, workspace, c.file) }, tableSource(c.origin, c.meaning, workspace, c.file)))
              : el('span', { className: 'yt-column-text' }, add(`col-add:${ci}`, () => editColumn(at, ci))),
            pen(`Change ${c.name}`, `col:${ci}`, () => editColumn(at, ci)));
        }))),
    ];
  }

  // ---- the cards ----
  function card(t, at) {
    const links = linksOf(groups, t);
    const linked = columnsLinked(t);
    const name = button(nameOf(t), 'yt-name', null, event => { event.stopPropagation(); select(at, true); });
    name.dataset.f = `card:${at}`;
    name.title = `${t.schema}.${t.name}`;
    const node = el('li', { className: `yt-card${t.excluded ? ' off' : ''}` },
      el('div', { className: 'yt-card-head' }, yourTablesIcon('table'), name,
        el('span', { className: 'yt-chip count' }, t.excluded ? 'Not used' : `${t.columns.length} columns`)),
      el('div', { className: 'yt-about' }, ...(t.meaning
        ? [el('span', { className: 'grow' }, t.meaning), pen(`Change the description of ${nameOf(t)}`, `pen:${at}`, () => editTable(at))]
        : [add(`add:${at}`, () => editTable(at))])),
      !many && el('ul', { className: 'yt-cols' }, ...t.columns.map(c => el('li', { className: c.excluded ? 'off' : '', title: c.meaning },
        columnIcon(c, linked), el('code', {}, c.name), el('span', { className: 'muted' }, c.type)))),
      el('div', { className: 'yt-chips' }, ...(!links.length ? [el('span', { className: 'muted small' }, 'No links')]
        : many ? [el('span', { className: 'yt-chip' }, yourTablesIcon('link'), links.length === 1 ? '1 link' : `${links.length} links`)]
          : links.map(chip))));
    node.addEventListener('click', () => select(at, true));
    return node;
  }

  // ---- the parts of the screen ----
  const cardList = el('ul', { className: `yt-cards${many ? ' many' : ''}`, ariaLabel: `Tables (${doc.tables.length})` });
  const side = el('section', { className: 'yt-side', ariaLabel: 'The picked table' });
  const sheet = el('dialog', { className: 'yt-sheet', ariaLabel: 'Table' });
  const nothing = el('p', { className: 'muted yt-nothing', role: 'status', hidden: true });
  const find = el('input', { type: 'search', placeholder: 'Find a table or column', ariaLabel: 'Find a table or column' });
  const bare = button('', 'yt-bare', null, () => {
    onlyBare = !onlyBare;
    filter();
  });
  const wordsButton = button('', '', null, editWords);
  const allButton = button('See all links', '', null, () => allLinks());
  allButton.prepend(yourTablesIcon('map'));
  const aboutButton = button('About this database', '', 'info', editAbout);
  wordsButton.dataset.f = 'words';
  aboutButton.dataset.f = 'about';
  // On a narrow page these show their icon alone (tables.css): the title says the name under the pointer.
  allButton.title = 'See all links';
  aboutButton.title = 'About this database';

  function filter() {
    const wanted = find.value.trim().toLowerCase();
    const count = doc.tables.filter(t => !t.meaning).length;
    if (!count) onlyBare = false;
    bare.hidden = !count;
    bare.title = `Show tables without a description (${count})`;
    bare.setAttribute('aria-pressed', String(onlyBare));
    bare.textContent = onlyBare ? 'Show all tables' : count === 1 ? '1 needs a description' : `${count} need a description`;
    doc.tables.forEach((t, i) => {
      const text = [`${t.schema}.${t.name}`, t.meaning, ...t.columns.flatMap(c => [c.name, c.meaning])].join('\n').toLowerCase();
      cards[i].hidden = (onlyBare && !!t.meaning) || !text.includes(wanted);
    });
    nothing.textContent = 'No table matches.';
    nothing.hidden = cards.some(c => !c.hidden);
  }
  find.addEventListener('input', filter);
  // Enter opens the named table.
  find.addEventListener('keydown', event => {
    if (event.key !== 'Enter' || !find.value.trim()) return;
    event.preventDefault();
    const named = tableMapFind(tableMapData(doc), find.value);
    const at = named ? doc.tables.findIndex(t => t.schema === named.schema && t.name === named.name) : cards.findIndex(c => !c.hidden);
    if (at < 0) {
      nothing.textContent = 'No table with that name.';
      nothing.hidden = false;
      return;
    }
    select(at, true);
    cards[at].scrollIntoView({ block: 'nearest' });
  });

  function drawSide() {
    side.replaceChildren(...detail().filter(Boolean));
    if (!sheet.open) return;
    const back = button('← All tables', '', null, () => sheet.close());
    back.dataset.f = 'back';
    side.replaceChildren();
    sheet.replaceChildren(el('div', { className: 'yt-sheet-top' }, back), ...detail().filter(Boolean));
  }

  function mark() {
    cards.forEach((node, i) => node.setAttribute('aria-current', String(i === picked && !phone.matches)));
  }

  function select(at, open) {
    if (at !== picked) problem = null;
    picked = at;
    mark();
    if (open && phone.matches && !sheet.open) sheet.showModal();
    drawSide();
    if (sheet.open) sheet.scrollTop = 0;
  }

  // Draws everything from the document, and puts the keyboard back on the control it was on.
  function draw() {
    const held = document.activeElement?.dataset?.f;
    const scrolled = cardList.scrollTop;
    groups = linkGroups(doc.tables, doc.joins);
    cards = doc.tables.map(card);
    cardList.replaceChildren(...cards);
    cardList.scrollTop = scrolled;
    wordsButton.replaceChildren(yourTablesIcon('words'), el('span', {}, `Team words (${doc.glossary.length})`));
    wordsButton.title = `Team words (${doc.glossary.length})`;
    mark();
    filter();
    drawSide();
    redrawAll?.();
    if (!held) return;
    // A button that the save took away hands over to the one that stands in its place.
    const [kind, at] = held.split(':');
    const other = { add: `pen:${at}`, pen: `add:${at}`, 'add-side': 'change', 'col-add': `col:${at}`, join: `card:${picked}` }[kind];
    const find = key => key && (sheet.open ? sheet : view).querySelector(`[data-f="${CSS.escape(key)}"]`);
    (find(held) ?? find(other))?.focus();
  }

  // ---- all links ----
  // The diagram of all tables (diagram.js) with every link under it, in a large dialog.
  function allLinks() {
    const box = el('dialog', { className: 'yt-all', ariaLabel: 'All links' });
    const start = () => data.tables.find(t => t.schema === doc.tables[picked].schema && t.name === doc.tables[picked].name) ?? null;
    let data = tableMapData(doc);
    const rows = el('div', { className: 'yt-all-links' });
    let only = null; // what was pressed on the picture: { table } or { joins }
    let linkCount = doc.joins.length;
    let wanted = ''; // a phone: the words in the search of tables
    let whole = false; // a phone: every link was asked for
    const map = diagram(data, start, (what, itself) => {
      // On a phone the list is not narrowed to the table the picture itself starts on.
      if (itself && phone.matches) return;
      only = what && (what.joins ? { joins: what.joins } : { table: data.tables.indexOf(what.table) });
      fill();
      rows.scrollTop = 0;
      if (what && phone.matches) rows.scrollIntoView({ block: 'nearest' });
    });
    const title = el('h2', {});
    const close = () => box.close();
    const cross = button('', 'ghost popup-x', 'close', close);
    cross.ariaLabel = 'Close';
    const fill = () => {
      title.textContent = `All links (${groups.length})`;
      const all = groups.map(group => ({ group, side: 'up', far: group.to }));
      const table = only && doc.tables[only.table];
      const named = t => `${t.schema}.${t.name}`.toLowerCase().includes(wanted);
      const picked = table ? linksOf(groups, table) : only?.joins ? all.filter(l => l.group.joins.some(at => only.joins.includes(at))) : all;
      // A link that is gone leaves all of them.
      const some = !!table || (!!only && picked.length > 0);
      const every = some && button('Show all links', 'small', null, () => {
        only = null;
        fill();
      });
      // A phone with many links: those of the searched tables, and ten of them until the rest is asked for.
      const list = !some && wanted ? all.filter(l => named(l.group.from.table) || named(l.group.to.table)) : some ? picked : all;
      const shortList = phone.matches && !table && !only?.joins && !whole && list.length > 10;
      rows.replaceChildren(problem ? formError(problem) : '',
        some ? el('div', { className: 'yt-row' }, el('h3', {}, table ? `Links of ${nameOf(table)} (${picked.length})` : 'This link'),
          el('span', { className: 'grow' }), every) : '',
        list.length || some ? linkRows(shortList ? list.slice(0, 10) : list, 'all') : el('p', { className: 'muted' }, 'No links found.'),
        shortList ? button(`Show all ${list.length}`, 'small yt-more', null, () => {
          whole = true;
          fill();
        }) : '',
        table && !picked.length ? el('p', { className: 'muted' }, 'No links to other tables.') : '');
    };
    redrawAll = () => {
      // The numbers of the links have moved: a picked link would be another one.
      if (only?.joins && doc.joins.length !== linkCount) only = null;
      linkCount = doc.joins.length;
      fill();
      data = tableMapData(doc);
      map.redraw(data);
    };
    box.addEventListener('close', () => {
      redrawAll = null;
      if (toastState.node && box.contains(toastState.node)) document.body.append(toastState.node);
      box.remove();
      allButton.focus();
    });
    // The search stands before the links; on a phone the picture is opened with its button.
    if (phone.matches) map.node.addEventListener('input', event => {
      if (event.target.type !== 'search') return;
      wanted = event.target.value.trim().toLowerCase();
      only = null;
      whole = false;
      fill();
    });
    box.append(el('div', { className: 'popup-head' }, title, cross),
      el('div', { className: 'yt-all-body' }, map.node, rows));
    fill();
    view.append(box);
    box.showModal();
  }

  view.classList.add('yt');
  const wide = () => {
    if (!phone.matches && sheet.open) sheet.close();
    mark();
  };
  phone.addEventListener('change', wide);
  sheet.addEventListener('close', () => {
    sheet.replaceChildren();
    if (view.isConnected) drawSide();
  });
  view.append(
    el('div', { className: 'yt-bar' }, titleRow('Your tables', workspace), find, bare,
      el('div', { className: 'yt-acts' }, allButton, wordsButton, aboutButton,
        el('a', { className: 'yt-go', href: `#/w/${id}/ask` }, icon('chat'), 'Go to Chat'))),
    notRead(saved) || '', nothing,
    el('div', { className: 'yt-split' }, cardList, side), sheet);
  draw();
}
