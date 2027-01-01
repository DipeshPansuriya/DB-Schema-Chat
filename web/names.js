// ---- names in SQL ----
// Which stored tables and columns a SQL text names. A reading aid for the screen, not a safety check.
const reserved = new Set(('all and any apply array as asc between both by case cast check collate column cross current default desc distinct'
  + ' else end escape except exists false fetch filter following for from full group having ilike in inner intersect interval into is'
  + ' join lateral leading left like limit natural not null nulls offset on only or order outer over partition preceding right rows'
  + ' select some symmetric then to top trailing true unbounded union unique using when where window with within').split(' '));
// Their first word inside the brackets is a part of a date, not a column.
const dateWords = new Set(['extract', 'datepart', 'dateadd', 'datediff', 'datename', 'datetrunc', 'date_part']);

function sqlTokens(sql) {
  const found = [];
  const rules = [
    ['skip', /\s+|--[^\n]*/y],
    ['string', /[eE]'(?:[^'\\]|\\[\s\S]|'')*'?|[nN]?'(?:[^']|'')*'?/y],
    ['string', /\$([A-Za-z_]*)\$[\s\S]*?(?:\$\1\$|$)/y],
    ['quoted', /"(?:[^"]|"")*"|\[(?:[^\]]|\]\])*\]/y],
    ['number', /\d+(?:\.\d+)?/y],
    ['word', /[\p{L}_@#][\p{L}\p{N}_$#]*/uy],
    ['punct', /[\s\S]/y],
  ];
  for (let at = 0; at < sql.length;) {
    // Block comments nest in PostgreSQL.
    if (sql.startsWith('/*', at)) {
      let depth = 0;
      do {
        const step = sql.startsWith('/*', at) ? 1 : sql.startsWith('*/', at) ? -1 : 0;
        depth += step;
        at += step ? 2 : 1;
      } while (depth && at < sql.length);
      continue;
    }
    for (const [kind, rule] of rules) {
      rule.lastIndex = at;
      const m = rule.exec(sql);
      if (!m) continue;
      at = rule.lastIndex;
      if (kind === 'skip') break;
      const text = kind !== 'quoted' ? m[0] : m[0].slice(1, -1).replaceAll(m[0][0] === '"' ? '""' : ']]', m[0][0] === '"' ? '"' : ']');
      found.push({ kind, text, word: kind === 'word' ? text.toLowerCase() : '' });
      break;
    }
  }
  return found;
}

// Dotted names become one token: `a.b`, `[a].[b]`, `t.*`.
function sqlNames(tokens) {
  const isName = t => t?.kind === 'quoted' || (t?.kind === 'word' && !reserved.has(t.word));
  const out = [];
  for (let i = 0; i < tokens.length; i++) {
    if (!isName(tokens[i])) { out.push(tokens[i]); continue; }
    const name = { kind: 'name', parts: [tokens[i].text], quoted: tokens[i].kind === 'quoted', star: false };
    while (tokens[i + 1]?.text === '.' && tokens[i + 2]) {
      const next = tokens[i + 2];
      if (next.text === '*') name.star = true;
      else if (next.kind === 'word' || next.kind === 'quoted') name.parts.push(next.text);
      else break;
      i += 2;
      if (name.star) break;
    }
    out.push(name);
  }
  return out;
}

const same = (a, b) => a.toLowerCase() === b.toLowerCase();

function namedInSql(sql, doc) {
  const tokens = sqlNames(sqlTokens(sql));
  const known = [...(doc.tables ?? []).map(item => ({ item, view: false })), ...(doc.views ?? []).map(item => ({ item, view: true }))];
  const named = new Map(); // item -> { item, view, all, columns: Set }
  const aliases = new Map();
  const cte = new Set();
  const gone = [];
  const used = new Set(); // tokens that are a table, an alias or the name of a CTE
  const matching = parts => {
    const [table, schema] = [parts.at(-1), parts.at(-2)];
    return known.filter(k => same(k.item.name, table) && (!schema || !k.item.schema || same(k.item.schema, schema)));
  };
  const entry = k => {
    if (!named.has(k.item)) named.set(k.item, { ...k, all: false, columns: new Set() });
    return named.get(k.item);
  };

  // `x AS (` or `x (a, b) AS (` after WITH or a comma.
  tokens.forEach((t, i) => {
    if (t.kind !== 'name' || !['with', 'recursive'].includes(tokens[i - 1]?.word) && tokens[i - 1]?.text !== ',') return;
    let at = i + 1;
    if (tokens[at]?.text === '(') while (at < tokens.length && tokens[at++].text !== ')');
    if (tokens[at]?.word === 'as' && tokens[at + 1]?.text === '(') {
      cte.add(t.parts[0].toLowerCase());
      used.add(t);
    }
  });

  // The tables: what follows FROM, JOIN, APPLY, or a comma of a FROM list. One frame for each open bracket.
  const frames = [{ fn: '', list: false }];
  let expect = false;
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    const frame = frames.at(-1);
    if (t.text === '(' && t.kind === 'punct') {
      frames.push({ fn: tokens[i - 1]?.parts?.at(-1).toLowerCase() ?? '', list: false });
      expect = false;
    } else if (t.text === ')' && t.kind === 'punct') {
      if (frames.length > 1) frames.pop();
      expect = false;
    } else if (t.word === 'from' && !['extract', 'trim', 'substring', 'overlay'].includes(frame.fn) && tokens[i - 1]?.word !== 'distinct'
      || t.word === 'join' || t.word === 'apply') {
      expect = frame.list = true;
    } else if (t.text === ',' && frame.list) {
      expect = true;
    } else if (['where', 'group', 'order', 'having', 'union', 'except', 'intersect', 'select', 'window', 'limit'].includes(t.word)) {
      expect = frame.list = false;
    } else if (expect && t.kind === 'name') {
      expect = false;
      if (tokens[i + 1]?.text === '(') continue; // a function that gives rows
      used.add(t);
      const local = t.parts.length === 1 && cte.has(t.parts[0].toLowerCase());
      const matches = local ? [] : matching(t.parts);
      if (!local && !matches.length) gone.push(t.parts.join('.'));
      const found = matches.map(entry);
      const alias = tokens[i + (tokens[i + 1]?.word === 'as' ? 2 : 1)];
      if (alias?.kind === 'name') {
        aliases.set(alias.parts[0].toLowerCase(), found);
        used.add(alias);
      }
    } else if (t.word !== 'only' && t.word !== 'lateral') {
      expect = false;
    }
  }

  // The columns.
  const add = (entries, column) => entries.forEach(e => {
    const hit = (e.item.columns ?? []).find(c => same(c.name, column));
    if (hit) e.columns.add(hit);
  });
  const open = [];
  let closedTop = false;
  tokens.forEach((t, i) => {
    const before = tokens[i - 1];
    if (t.kind === 'punct' && t.text === '(') open.push(before?.word || before?.parts?.at(-1).toLowerCase() || '');
    if (t.kind === 'punct' && t.text === ')') closedTop = open.pop() === 'top';
    const afterTop = before?.kind === 'number' && (tokens[i - 2]?.word === 'top' || tokens[i - 2]?.text === '(' && tokens[i - 3]?.word === 'top')
      || before?.text === ')' && closedTop;
    if (t.text === '*' && t.kind === 'punct') {
      if (['select', 'distinct', 'all'].includes(before?.word) || before?.text === ',' || afterTop) named.forEach(e => { e.all = true; });
      return;
    }
    if (t.kind !== 'name' || used.has(t) || tokens[i + 1]?.text === '(' || tokens[i + 1]?.kind === 'string') return;
    const column = t.parts.at(-1);
    if (t.star || t.parts.length > 1) {
      const owner = t.star ? t.parts : t.parts.slice(0, -1);
      const entries = aliases.get(owner.at(-1).toLowerCase()) ?? matching(owner).filter(k => named.has(k.item)).map(entry);
      if (t.star) entries.forEach(e => { e.all = true; });
      else add(entries, column);
      return;
    }
    // A new name given to a value: `AS total`, or `sum(x) total`.
    if (before?.word === 'as' || before?.word === 'end' || (!afterTop && (['name', 'number', 'string'].includes(before?.kind) || before?.text === ')'))) return;
    if (before?.text === '(' && dateWords.has(open.at(-1))) return;
    add([...named.values()], column);
  });

  return {
    tables: [...named.values()].map(e => ({ ...e, columns: (e.item.columns ?? []).filter(c => e.all || e.columns.has(c)) })),
    gone,
  };
}
// A column's own description when it is short enough to stand as its name; else ''.
const shortMeaning = column => {
  const text = (column?.meaning ?? '').trim().replace(/\.$/, '');
  return text.length <= 28 ? text : '';
};
// What each SELECT of the SQL lists: the name every value gets, and whether the value is a column as it stands.
function selectLists(tokens) {
  const lists = [];
  tokens.forEach((start, from) => {
    if (start.word !== 'select') return;
    const items = [[]];
    let depth = 0;
    for (let i = from + 1; i < tokens.length; i++) {
      const t = tokens[i];
      if (t.text === '(') depth++;
      else if (t.text === ')' && !depth--) break;
      else if (!depth && (t.text === ';' || ['where', 'group', 'order', 'having', 'limit', 'union', 'except', 'intersect'].includes(t.word)
        || t.word === 'from' && tokens[i - 1].word !== 'distinct')) break;
      if (!depth && t.text === ',') items.push([]);
      else items.at(-1).push(t);
    }
    // DISTINCT, ALL, ON (...) and TOP n stand before the first value.
    const first = items[0];
    while (['distinct', 'all', 'on', 'top'].includes(first[0]?.word)) {
      const word = first.shift().word;
      if (word === 'top' && first[0]?.kind === 'number') first.shift();
      else if ((word === 'top' || word === 'on') && first[0]?.text === '(') {
        let open = 0;
        do { const text = first.shift().text; open += text === '(' ? 1 : text === ')' ? -1 : 0; } while (open && first.length);
      }
    }
    lists.push(items.map(item => {
      const named = t => (t?.kind === 'name' ? t.parts.at(-1) : t?.kind === 'string' ? t.text.replace(/^[nN]?'|'$/g, '') : '');
      const star = item.length === 1 && (item[0].text === '*' || item[0].star);
      // SQL Server also writes `name = value`.
      if (item[1]?.text === '=') return { name: named(item[0]), column: false };
      const name = named(item.at(-1));
      const column = item[0]?.kind === 'name'
        && (item.length === 1 || (item.length === 2 || item.length === 3 && item[1].word === 'as') && same(named(item[0]), name));
      return { name, column, star };
    }));
  });
  return lists;
}
// The headings of a result: the short description of the column, else the name in words. A description is used only
// where the value is one column of one used table: not for a new name, a calculation or a name that two tables have.
// The real names stay in titles, downloads and copies.
function columnTitles(columns, sql, doc) {
  const read = sql && sql.length <= longestNamedSql;
  const tables = read ? namedInSql(sql, doc).tables : [];
  const tokens = read ? sqlNames(sqlTokens(sql)) : [];
  const lists = selectLists(tokens);
  // A UNION mixes two columns under one name, and `x (a, b)` gives columns new names.
  const mixed = tokens.some((t, i) => ['union', 'except', 'intersect'].includes(t.word)
    || t.text === ')' && tokens[i + 1]?.word === 'as' && tokens[i + 2]?.text === '('
    || t.text === ')' && tokens[tokens[i + 1]?.word === 'as' ? i + 2 : i + 1]?.kind === 'name'
      && tokens[tokens[i + 1]?.word === 'as' ? i + 3 : i + 2]?.text === '(');
  return columns.map(name => {
    const owners = tables.flatMap(t => (t.item.columns ?? []).filter(c => same(c.name, name)));
    const given = lists.flat().filter(v => same(v.name, name));
    const asItStands = !mixed && given.every(v => v.column) && lists[0]?.some(v => v.star || v.column && same(v.name, name));
    const short = owners.length === 1 && asItStands ? shortMeaning(owners[0]) : '';
    if (short) return short;
    const words = name.replaceAll('_', ' ').trim();
    return words ? words[0].toUpperCase() + words.slice(1) : name;
  });
}
// ---- end of names in SQL ----

const changedElsewhere = 'This was changed somewhere else. Close the table, open it and try again.';
const notStored = 'Not in the stored tables any more.';
const changedOnScreen = 'This was changed somewhere else, so nothing was saved. What you typed is still here: copy it, reload the page and change it again.';
const wrongJoinNote = 'A wrong join is no longer suggested to the model. SQL that uses it is not refused.';
const tableIn = (doc, { schema, name }) => doc.tables.find(t => t.schema === schema && t.name === name);

// Changes one meaning in the document as stored now. `find` picks the table or column, `shown` is the text the person
// was looking at: another one there now means someone else wrote it meanwhile, and it stays.
async function saveMeaning(id, find, shown, text) {
  const { version, doc } = await api('GET', `/workspaces/${id}/knowledge`);
  const target = find(doc);
  if (!target) throw new Error(notStored);
  if (target.meaning !== shown) throw new Error(changedElsewhere);
  target.meaning = text;
  target.origin = 'user';
  try {
    await api('PUT', `/workspaces/${id}/knowledge`, { version, doc });
  } catch (error) {
    throw error.code === 'STALE' ? new Error(changedElsewhere) : error;
  }
  return doc;
}

// Marks one join of the document as stored now wrong, or right again.
async function saveJoin(id, { from, to }, excluded) {
  const { version, doc } = await api('GET', `/workspaces/${id}/knowledge`);
  const target = doc.joins.find(j => j.from === from && j.to === to);
  if (!target) throw new Error('This join is not stored any more.');
  target.excluded = excluded;
  try {
    await api('PUT', `/workspaces/${id}/knowledge`, { version, doc });
  } catch (error) {
    throw error.code === 'STALE' ? new Error(changedElsewhere) : error;
  }
  return doc;
}

// One meaning with the line that says where it came from, and with `save` an Edit that changes it in place.
function described(name, item, origin, workspace, save) {
  const body = el('div', {});
  const show = () => {
    const edit = save && button('Edit', 'ghost small', 'edit', open);
    if (edit) edit.ariaLabel = `Edit the description of ${name}`;
    body.replaceChildren(...[item.meaning && el('p', {}, item.meaning),
      el('small', { className: 'source' }, sourceLabel(origin(), item.meaning, workspace, item.file)), edit].filter(Boolean));
    return edit;
  };
  function open() {
    const input = el('textarea', { rows: 2, value: item.meaning, ariaLabel: `Meaning of ${name}` });
    const status = el('div', { role: 'status' });
    const keep = el('button', { className: 'primary small' }, 'Save');
    const close = () => show().focus();
    const editor = el('form', {}, input, el('div', { className: 'toolbar' }, keep, button('Cancel', 'small', null, close)), status);
    editor.addEventListener('keydown', event => { if (event.key === 'Escape') close(); });
    editor.addEventListener('submit', async event => {
      event.preventDefault();
      keep.disabled = true;
      try {
        await save(item.meaning, input.value);
        item.meaning = input.value;
        origin = () => 'user';
        close();
      } catch (error) {
        status.replaceChildren(formError(error));
        keep.disabled = false;
      }
    });
    body.replaceChildren(editor);
    input.focus();
  }
  show();
  return el('div', { className: 'column' }, el('div', { className: 'name' }, el('code', {}, name)), body);
}

// Reading names takes longer than the text is long (each unclosed `[` is read to the end), so a very long one is left.
const longestNamedSql = 20000;

// Under an answer: the tables its SQL names, each opening in place. `sql` is read again when the person edits it.
// `after` is what follows a saved change.
function usedInAnswer(id, sql, workspace, known, after) {
  const node = el('div', { className: 'used', role: 'group', ariaLabel: 'Used in this answer' });
  const done = el('div', { role: 'status' });
  const saver = find => async (shown, text) => {
    known.doc = await saveMeaning(id, find, shown, text);
    done.replaceChildren(el('p', {}, 'Saved. The next question uses it.'), after());
  };
  const fill = (box, { item, view, all, columns }) => {
    // A view is changed where views are written, not here.
    const table = view ? item : tableIn(known.doc, item);
    if (!table) return box.replaceChildren(el('p', { className: 'muted' }, notStored));
    const row = c => {
      const column = (table.columns ?? []).find(x => x.name === c.name);
      if (!column) return el('p', { className: 'muted' }, el('code', {}, c.name), ': ', notStored);
      return described(c.name, { ...column }, () => (view ? table.origin : column.origin), workspace,
        !view && saver(doc => tableIn(doc, item)?.columns.find(x => x.name === c.name)));
    };
    box.replaceChildren(described(item.name, { ...table }, () => table.origin, workspace, !view && saver(doc => tableIn(doc, item))),
      el('h3', {}, all ? 'All columns' : 'Columns named in this SQL'),
      ...(columns.length ? columns.map(row) : [el('p', { className: 'muted' }, 'No column is named.')]));
  };
  const joinsOf = tables => {
    const inside = end => tables.find(t => end.toLowerCase().startsWith(`${t.item.schema}.${t.item.name}.`.toLowerCase()));
    const short = end => end.split('.').slice(1).join('.');
    const joins = known.doc.joins.filter(j => inside(j.from) && inside(j.to));
    const row = j => {
      const [wrongRow, box] = check('This join is wrong', j.excluded);
      const mark = badge('Not used in questions', 'warn');
      mark.hidden = !j.excluded;
      box.addEventListener('change', async () => {
        box.disabled = true;
        try {
          known.doc = await saveJoin(id, j, box.checked);
          mark.hidden = !box.checked;
          drawMap(tables, sql());
          done.replaceChildren(el('p', {}, 'Saved. The next question uses it.'), after());
        } catch (error) {
          box.checked = !box.checked;
          done.replaceChildren(formError(error));
        }
        box.disabled = false;
      });
      return el('li', {}, el('span', { className: 'grow' }, el('code', {}, short(j.from)), ' to ', el('code', {}, short(j.to))),
        badge(joinLabel(j.origin, j.file)), mark, wrongRow);
    };
    return joins.length ? [el('h3', {}, 'Joins'), el('p', { className: 'muted' }, wrongJoinNote), el('ul', { className: 'joins' }, ...joins.map(row))] : [];
  };
  // The answer map (answermap.js), under the "Used:" buttons; hidden while there is none.
  const mapBox = el('div', {});
  const drawMap = (tables, text) => {
    const map = answerMap(tables, text, known.doc);
    mapBox.replaceChildren(...(map ? [map] : []));
    mapBox.hidden = !map;
  };
  let drawn; // what the list shows now
  const draw = () => {
    const text = sql();
    if (text.length > longestNamedSql) {
      drawn = null;
      node.hidden = false;
      node.replaceChildren(el('p', { className: 'muted' }, 'This SQL is too long to list its names.'));
      return;
    }
    const { tables, gone } = namedInSql(text, known.doc);
    // Typing seldom changes the names, and an open panel stays as it is when they do not change.
    const key = JSON.stringify([tables.map(t => [t.item.schema, t.item.name, t.all, t.columns.map(c => c.name)]), gone, answerMapKey(text, known.doc)]);
    if (key === drawn) return;
    drawn = key;
    const panels = tables.map(() => el('div', { className: 'used-table', hidden: true }));
    drawMap(tables, text);
    const joinBox = el('div', { hidden: true }, ...joinsOf(tables));
    // A line for each table: its name, which opens it in place, and what it holds.
    const rows = tables.map((t, i) => {
      const toggle = button(t.item.name, 'used-name', null, async () => {
        const open = panels[i].hidden;
        if (open) {
          // Read again at each opening: another screen or tab may have changed a text.
          try {
            known.doc = (await api('GET', `/workspaces/${id}/knowledge`)).doc;
            fill(panels[i], t);
            joinBox.replaceChildren(...joinsOf(tables));
            drawMap(tables, sql());
          } catch (error) {
            panels[i].replaceChildren(formError(error));
          }
        }
        panels[i].hidden = !open;
        toggle.setAttribute('aria-expanded', String(open));
        joinBox.hidden = panels.every(p => p.hidden);
      });
      toggle.setAttribute('aria-expanded', 'false');
      const meaning = (t.view ? t.item : tableIn(known.doc, t.item))?.meaning;
      return [el('p', { className: 'used-row' }, toggle, meaning ? ` ${meaning}` : ''), panels[i]];
    });
    // One table and no join in the text: nothing was joined, and that is said.
    const alone = tables.length === 1 && !gone.length && !/\bjoin\b/i.test(text);
    node.replaceChildren(...[
      tables.length + gone.length > 0 && el('h3', {}, 'Used in this answer'),
      ...rows.flat(), ...gone.map(name => el('p', { className: 'muted' }, el('code', {}, name), ': ', notStored)),
      alone && el('h3', {}, 'How the tables join'),
      alone && el('p', { className: 'muted small' }, 'One table was enough, so nothing was joined.'),
      mapBox, joinBox, done,
    ].filter(Boolean));
    node.hidden = !tables.length && !gone.length;
  };
  draw();
  return [node, draw];
}

