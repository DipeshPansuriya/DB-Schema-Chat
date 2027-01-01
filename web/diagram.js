// The diagram of all tables, the second view of the table map card (tablemap.js calls diagram(data); map.js draws).
// `data` is what tableMapData() keeps. Returns { node, redraw(data) }.

// ---- diagram ----
// The functions from here to diagram() only work things out, so that they can be run without a page.
const diagramLimit = 100; // tables drawn at most
const diagramListed = 50; // joins written under one table in the list
const diagramBox = { w: 160, h: 28, across: 72, down: 20, edge: 24 };
const diagramKinds = ['map-solid', 'map-guess', 'map-wrong'];

// The tables the filters leave. `near` also shows the tables one join away from them. Only the joins of the tables
// that are left are read, and none when there are too many of them to draw.
function diagramShown(data, { schema, search, near }) {
  const wanted = search.trim().toLowerCase();
  const found = new Set(data.tables.filter(t => (!schema || t.schema === schema)
    && (!wanted || `${t.schema}.${t.name}`.toLowerCase().includes(wanted))));
  if (near && (wanted || schema) && found.size <= diagramLimit) {
    for (const table of [...found]) {
      for (const { from, to } of data.of.get(table) ?? []) {
        if (from.table) found.add(from.table);
        if (to.table) found.add(to.table);
      }
    }
  }
  const total = found.size;
  return { total, over: total > diagramLimit, tables: total > diagramLimit ? [] : [...found].sort(tableMapOrder) };
}

// One entry for each pair of shown tables that a join links, from the table that holds the key. `a` and `b` are places
// in `tables`; a join to itself has the two alike.
function diagramLinks(data, tables) {
  const at = new Map(tables.map((t, i) => [t, i]));
  const links = new Map();
  tables.forEach((table, a) => {
    for (const { join, from, to } of data.of.get(table) ?? []) {
      // Each join is met here once more at its other table; it is taken at the one that holds the key.
      if (from.table !== table || !at.has(to.table)) continue;
      const b = at.get(to.table);
      const key = a * tables.length + b;
      if (!links.has(key)) links.set(key, { a, b, pairs: [] });
      links.get(key).pairs.push({ text: `${from.column} → ${to.column}`, ...mapJoin(join) });
    }
  });
  return [...links.values()].sort((x, y) => x.a - y.a || x.b - y.b).map(link => {
    const classes = new Set(link.pairs.map(p => p.line));
    return { ...link, line: diagramKinds.find(c => classes.has(c)) };
  });
}

// The column of each table: one right of the furthest table it refers to, the first when it refers to none. A circle
// of keys is cut at its first table by name (the tables come sorted), which then no longer counts the next one in it.
// A join marked wrong is no key, and does not count.
function diagramColumns(count, links) {
  const refers = Array.from({ length: count }, () => new Set());
  const users = Array.from({ length: count }, () => []);
  for (const { a, b, line } of links) {
    if (a === b || line === 'map-wrong') continue;
    refers[a].add(b);
    users[b].push(a);
  }
  const waiting = refers.map(set => new Set(set));
  const column = Array(count).fill(-1);
  const ready = waiting.flatMap((set, i) => (set.size ? [] : [i]));
  let placed = 0;
  let first = 0;
  while (placed < count) {
    if (!ready.length) {
      // Only circles, and what hangs on them, are left. Follow the keys until a table comes round again.
      while (column[first] >= 0) first++;
      const seen = new Map();
      const path = [];
      for (let i = first; !seen.has(i); i = Math.min(...waiting[i])) {
        seen.set(i, path.length);
        path.push(i);
      }
      const last = path.at(-1);
      const circle = path.slice(seen.get(Math.min(...waiting[last])));
      const cut = Math.min(...circle);
      const next = circle[(circle.indexOf(cut) + 1) % circle.length];
      waiting[cut].delete(next);
      refers[cut].delete(next);
      if (!waiting[cut].size) ready.push(cut);
      continue;
    }
    const i = ready.pop();
    column[i] = Math.max(-1, ...[...refers[i]].map(j => column[j])) + 1;
    placed++;
    for (const u of users[i]) {
      if (waiting[u].delete(i) && !waiting[u].size) ready.push(u);
    }
  }
  return column;
}

// The places of the boxes and lines for `tables` (sorted by name): columns by the direction of the keys, each column in
// the order of the tables referred to, and the tables without any join in a grid below. The same input gives the same
// picture, and no box lies over another.
function diagramLayout(data, tables) {
  const { w, h, across, down, edge } = diagramBox;
  const links = diagramLinks(data, tables);
  const column = diagramColumns(tables.length, links);
  const alone = tables.map(t => !data.of.get(t)?.length);
  const columns = [];
  tables.forEach((_, i) => {
    if (!alone[i]) (columns[column[i]] ??= []).push(i);
  });
  const targets = tables.map(() => []);
  for (const { a, b } of links) if (column[b] < column[a]) targets[a].push(b);

  const boxes = tables.map((table, i) => ({ table, name: tableMapName(data, table), x: 0, y: 0, w, h, at: i }));
  let bottom = edge;
  let placedColumns = 0;
  // A column can be empty when a table in it was filtered to the grid below; it takes no room.
  for (const list of columns) {
    if (!list) continue;
    const place = new Map(list.map(i => {
      const ys = targets[i].map(j => boxes[j].y);
      return [i, ys.length ? ys.reduce((sum, y) => sum + y, 0) / ys.length : 0];
    }));
    list.sort((x, y) => place.get(x) - place.get(y) || x - y);
    list.forEach((i, row) => {
      boxes[i].x = edge + placedColumns * (w + across);
      boxes[i].y = edge + row * (h + down);
    });
    bottom = Math.max(bottom, edge + list.length * (h + down) - down);
    placedColumns++;
  }

  let width = placedColumns ? 2 * edge + placedColumns * (w + across) - across : 0;
  const heads = [];
  const grid = tables.flatMap((_, i) => (alone[i] ? [i] : []));
  if (grid.length) {
    const top = placedColumns ? bottom + 2 * down : edge;
    const inRow = Math.max(placedColumns ? 1 : 0, Math.floor((width - 2 * edge + down) / (w + down)),
      Math.min(5, grid.length));
    heads.push({ x: edge, y: top, text: 'No joins' });
    grid.forEach((i, n) => {
      boxes[i].x = edge + (n % inRow) * (w + down);
      boxes[i].y = top + 12 + Math.floor(n / inRow) * (h + down);
    });
    bottom = boxes[grid.at(-1)].y + h;
    width = Math.max(width, 2 * edge + inRow * (w + down) - down);
  }

  const lines = links.map(link => {
    const from = boxes[link.a];
    const to = boxes[link.b];
    const [start, end] = [from.y + h / 2, to.y + h / 2];
    let points;
    if (link.a === link.b) {
      const right = from.x + w;
      points = [[right, from.y + 6], [right + 14, from.y + 6], [right + 14, from.y + h - 6], [right, from.y + h - 6]];
    } else if (from.x > to.x) {
      points = [[from.x, start], [from.x - across / 2, start], [to.x + w + across / 2, end], [to.x + w, end]];
    } else if (from.x < to.x) {
      points = [[from.x + w, start], [from.x + w + across / 2, start], [to.x - across / 2, end], [to.x, end]];
    } else {
      // The same column, in a circle of keys: round by the right side.
      const side = from.x + w + across / 3;
      points = [[from.x + w, start], [side, start], [side, end], [to.x + w, end]];
    }
    return { a: link.a, b: link.b, line: link.line, pairs: link.pairs, points };
  });

  return { width, height: bottom + edge, boxes, lines, heads };
}

// What stands out when the table at `chosen` is chosen: it, its lines and their other ends, and the columns written
// over each of those.
function diagramMarks(picture, chosen) {
  const boxes = new Set([chosen]);
  const lines = new Set();
  const words = new Map();
  picture.lines.forEach((line, i) => {
    if (line.a !== chosen && line.b !== chosen) return;
    const far = line.a === chosen ? line.b : line.a;
    lines.add(i);
    boxes.add(far);
    if (!words.has(far)) words.set(far, []);
    words.get(far).push(...line.pairs.map(p => (p.word === 'foreign key' ? p.text : `${p.text}, ${p.word}`)));
  });
  const labels = [...words].map(([at, all]) => {
    const box = picture.boxes[at];
    return { x: box.x + box.w / 2, y: box.y - 5, room: box.w, text: all.length > 1 ? `${all[0]} +${all.length - 1}` : all[0] };
  });
  return { boxes, lines, labels };
}

// The same facts as the picture: each shown table with its joins, also those to tables that are not drawn.
function diagramList(data, tables) {
  const shown = new Set(tables);
  return tables.map(table => {
    const all = data.of.get(table) ?? [];
    const joins = all.slice(0, diagramListed).map(({ join, from, to }) => {
      const out = from.table === table;
      const far = out ? to : from;
      const how = `${from.column} → ${to.column}, ${mapJoin(join).word}`;
      if (from.table === to.table) return `refers to itself: ${how}`;
      const note = !far.table ? ' (not stored)' : !shown.has(far.table) ? ' (not shown)' : '';
      return `${out ? 'refers to' : 'referred to by'} ${tableMapName(data, far)}${note}: ${how}`;
    });
    return { table, name: tableMapName(data, table), excluded: !!table.excluded, joins, more: all.length - joins.length };
  });
}

const diagramSay = (tables, joins) => `${tables} ${tables === 1 ? 'table' : 'tables'} and ${joins} `
  + `${joins === 1 ? 'join' : 'joins'} shown.`;
const diagramOver = total => `${total} tables. Choose a schema or search to show ${diagramLimit} or fewer.`;
// ---- end of diagram ----

function diagram(data) {
  let shown = null; // what diagramShown() gave
  let picture = null;
  let chosen = null; // a table
  let svg = null;
  let items = new Map(); // table -> its button in the list

  const [schemaRow, schema] = select('Schema', [['', 'All schemas']], '');
  const [searchRow, search] = field('Search tables', { type: 'search', autocomplete: 'off', placeholder: 'Table name' });
  const [nearRow, near] = check('Also show the tables they join to', false);
  const status = el('p', { role: 'status', className: 'muted' });
  const about = el('p', { className: 'muted', id: 'diagram-about' },
    'Solid line: foreign key or confirmed. Dashed: guess. Dotted: marked wrong. '
    + 'The arrow points at the table referred to.');
  const frame = el('div', { className: 'diagram-frame' });
  const canvas = el('div', { className: 'diagram-canvas' }, frame, about);
  const list = el('ul', { className: 'diagram-list', ariaLabel: 'Tables shown' });
  const body = el('div', { className: 'diagram-body' }, list, canvas);
  const node = el('div', { className: 'diagram' },
    el('div', { className: 'diagram-filters' }, schemaRow, searchRow, nearRow), status, body);

  const chosenAt = () => picture.boxes.findIndex(b => b.table === chosen);

  // The chosen table's lines and neighbours stand out and the rest fade.
  function mark() {
    for (const [table, press] of items) press.setAttribute('aria-pressed', String(table === chosen));
    if (!svg) return;
    const at = chosenAt();
    const marks = at < 0 ? null : diagramMarks(picture, at);
    svg.classList.toggle('diagram-picked', !!marks);
    svg.querySelectorAll('.map-line').forEach((n, i) => n.classList.toggle('diagram-on', !!marks?.lines.has(i)));
    svg.querySelectorAll('.map-box').forEach((n, i) => {
      n.classList.toggle('diagram-on', !!marks?.boxes.has(i));
      n.classList.toggle('map-middle', i === at);
    });
    svg.querySelector('.diagram-words').replaceChildren(...(marks?.labels ?? [])
      .map(l => resultsLabel(l.x, l.y, 'middle', l.text, l.room)));
  }

  function choose(table) {
    chosen = table === chosen ? null : table;
    mark();
    if (!chosen) {
      status.textContent = 'No table chosen.';
      return;
    }
    const near = tableMapNear(data, chosen);
    status.textContent = tableMapSay(tableMapName(data, chosen), near.parents.length, near.children.length);
  }

  function draw() {
    svg = resultsSvg('svg', { viewBox: `0 0 ${picture.width} ${picture.height}`, role: 'application', tabindex: 0,
      'aria-label': 'Diagram of all tables', 'aria-describedby': 'diagram-about' },
    ...picture.lines.map(l => mapLine(l.points, l.line)),
    ...picture.boxes.map(b => {
      const box = mapBox(b.x, b.y, b.w, b.h, [b.name], '');
      box.addEventListener('click', () => choose(b.table));
      return box;
    }),
    ...picture.heads.map(head => {
      const words = resultsLabel(head.x, head.y, 'start', head.text, picture.width);
      words.setAttribute('class', 'map-title');
      return words;
    }),
    resultsSvg('g', { class: 'diagram-words' }));
    frame.replaceChildren(svg);
  }

  // Reads the filters and draws anew.
  function show() {
    shown = diagramShown(data, { schema: schema.value, search: search.value, near: near.checked });
    body.hidden = shown.over || !shown.total;
    items = new Map();
    svg = picture = null;
    if (body.hidden) {
      frame.replaceChildren();
      list.replaceChildren();
      status.textContent = shown.over ? diagramOver(shown.total) : 'No table matches.';
      return;
    }
    if (!shown.tables.includes(chosen)) chosen = null;
    picture = diagramLayout(data, shown.tables);
    draw();
    list.replaceChildren(...diagramList(data, shown.tables).map(entry => {
      const press = button(entry.name, 'small', null, () => choose(entry.table));
      items.set(entry.table, press);
      return el('li', {}, press, entry.excluded && ' Excluded',
        entry.joins.length ? el('ul', {}, ...entry.joins.map(text => el('li', {}, text)),
          entry.more > 0 && el('li', {}, `and ${entry.more} more joins`)) : el('small', {}, 'No joins'));
    }));
    status.textContent = diagramSay(shown.tables.length, picture.lines.reduce((sum, l) => sum + l.pairs.length, 0));
    mark();
  }

  function fill() {
    const names = [...new Set(data.tables.map(t => t.schema))].sort((a, b) => a.localeCompare(b));
    const kept = names.includes(schema.value) ? schema.value : '';
    schema.replaceChildren(...['', ...names.filter(Boolean)].map(n => el('option', { value: n }, n || 'All schemas')));
    schema.value = kept;
  }

  schema.addEventListener('change', show);
  search.addEventListener('input', show);
  near.addEventListener('change', show);
  fill();
  show();

  return {
    node,
    redraw(next) {
      // The chosen table is found again in the new copy by its names.
      const old = chosen;
      data = next;
      chosen = old && (data.tables.find(t => t.schema === old.schema && t.name === old.name) ?? null);
      fill();
      show();
    },
  };
}
