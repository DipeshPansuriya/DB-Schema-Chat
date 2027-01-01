// The table map on "Your tables" (map.js draws). review() in review.js calls tableMap(doc, workspace, openTable).
// `doc` is the knowledge document, edited in place just before a save: redraw() is called only after a save went through.
// openTable({ schema, name }) opens that table's description in the list below and moves the focus to it.
// Returns nothing while there is no map, else { node: the card, show(table) for "Show on map", redraw() }.

// ---- table map ----
// The functions from here to tableMap() only work things out, so that they can be run without a page.
const tableMapPage = 8; // neighbours shown on one side
const tableMapShownPairs = 3; // column pairs written for one neighbour
const tableMapWide = 592; // room for the picture in a card of 40rem
const tableMapOrder = (a, b) => a.name.localeCompare(b.name) || a.schema.localeCompare(b.schema);

// A copy of what is saved, so that an edit on the screen that is not saved does not reach the map.
function tableMapData(doc) {
  const tables = doc.tables.map(({ schema, name, meaning, excluded }) => ({ schema, name, meaning, excluded }));
  const joins = doc.joins.map(({ from, to, origin, confirmed, excluded }) => ({ from, to, origin, confirmed, excluded }));
  // Worked out here once; the map then reads only the joins of the table it shows.
  const { all, of } = mapResolve(joins, tables);
  const schemas = new Set([...tables, ...all.flatMap(j => [j.from, j.to])].map(t => t.schema));
  schemas.delete('');
  return { tables, of, schemas: schemas.size };
}

// A table's name as the map writes it: with its schema only when there is more than one.
const tableMapName = (data, t) => (data.schemas > 1 && t.schema ? `${t.schema}.${t.name}` : t.name);

// The tables one join away: those `table` refers to, those that refer to it, and its joins to itself.
function tableMapNear(data, table) {
  const sides = { parents: new Map(), children: new Map() };
  const self = [];
  for (const { join, from, to } of data.of.get(table) ?? []) {
    const pair = { from: from.column, to: to.column, text: `${from.column} → ${to.column}`, ...mapJoin(join) };
    if (from.table === to.table) {
      self.push(pair);
      continue;
    }
    const [side, far] = from.table === table ? [sides.parents, to] : [sides.children, from];
    const key = far.table ?? `${far.schema}.${far.name}`;
    if (!side.has(key)) side.set(key, { schema: far.schema, name: far.name, table: far.table, pairs: [] });
    side.get(key).pairs.push(pair);
  }
  const sorted = side => [...side.values()].sort(tableMapOrder);
  return { parents: sorted(sides.parents), children: sorted(sides.children), self };
}

// The table with the most joins, the first by name among equals.
function tableMapStart(data) {
  const count = t => data.of.get(t)?.length ?? 0;
  return [...data.tables].sort((a, b) => count(b) - count(a) || tableMapOrder(a, b))[0] ?? null;
}

// The table of that name, else the first that contains the text; null when there is none.
function tableMapFind(data, text) {
  const typed = text.trim();
  const wanted = typed.toLowerCase();
  if (!wanted) return null;
  const whole = t => `${t.schema}.${t.name}`;
  const sorted = [...data.tables].sort(tableMapOrder);
  return sorted.find(t => t.name === typed || whole(t) === typed)
    ?? sorted.find(t => t.name.toLowerCase() === wanted || whole(t).toLowerCase() === wanted)
    ?? sorted.find(t => whole(t).toLowerCase().includes(wanted)) ?? null;
}

const tableMapSay = (name, parents, children) => `${name}: refers to ${parents} ${parents === 1 ? 'table' : 'tables'}, `
  + `${children} ${children === 1 ? 'refers' : 'refer'} to it.`;

// What is written for a neighbour's columns. A foreign key has no word on the picture; the list says it.
function tableMapPairLines(pairs) {
  const lines = pairs.slice(0, tableMapShownPairs).flatMap(p => (p.word === 'foreign key' ? [p.text] : [p.text, p.word]));
  if (pairs.length > tableMapShownPairs) lines.push(`+${pairs.length - tableMapShownPairs} more`);
  return lines;
}

// One neighbour as a box: what is written, how it looks, what a screen reader says, and its line.
function tableMapNeighbour(data, table, side, nb) {
  const name = tableMapName(data, nb);
  const note = !nb.table ? 'not stored' : nb.table.excluded ? 'Excluded' : null;
  const says = [name, side === 'parents' ? `${tableMapName(data, table)} refers to it` : `refers to ${tableMapName(data, table)}`,
    ...nb.pairs.map(p => `${p.from} to ${p.to}, ${p.word}`), note].filter(Boolean);
  const classes = nb.pairs.map(p => p.line);
  return {
    box: { side, lines: note ? [name, note] : [name], kind: nb.table ? '' : 'map-gone', press: !!nb.table, label: says.join(', '), table: nb.table },
    pairs: tableMapPairLines(nb.pairs),
    line: ['map-solid', 'map-guess', 'map-wrong'].find(c => classes.includes(c)),
  };
}

// The picture of `table` in `width` pixels: its boxes, lines and words, with a place for each. `pages` says which
// eight of each side. Wide, the two sides stand left and right; narrow, everything is one stack.
function tableMapLayout(data, table, width, pages) {
  const near = tableMapNear(data, table);
  const wide = width >= tableMapWide;
  const name = tableMapName(data, table);
  const out = { wide, width, boxes: [], lines: [], texts: [], more: {} };
  const heads = { parents: `${name} refers to`, children: `Refer to ${name}` };
  const shown = {};
  for (const side of ['parents', 'children']) {
    const total = near[side].length;
    const count = Math.max(1, Math.ceil(total / tableMapPage));
    const page = Math.min(Math.max(0, pages[side]), count - 1);
    shown[side] = near[side].slice(page * tableMapPage, (page + 1) * tableMapPage)
      .map(nb => tableMapNeighbour(data, table, side, nb));
    out.more[side] = { page, pages: count, hidden: total - shown[side].length };
  }
  const middle = { side: 'middle', lines: table.excluded ? [name, 'Excluded'] : [name], kind: 'map-middle', press: true,
    label: `${name}, in the middle${table.excluded ? ', Excluded' : ''}`, table };
  const middleHeight = table.excluded ? 44 : 34;
  const alone = !near.self.length && !near.parents.length && !near.children.length;
  const below = alone ? ['This table has no stored joins.'] : [];
  if (near.self.length) {
    below.push('Refers to itself:', ...near.self.slice(0, tableMapShownPairs)
      .map(p => (p.word === 'foreign key' ? p.text : `${p.text}, ${p.word}`)));
    if (near.self.length > tableMapShownPairs) below.push(`+${near.self.length - tableMapShownPairs} more`);
  }
  const text = (x, y, anchor, words, room, kind) => out.texts.push({ x, y, anchor, text: words, room, kind });
  const line = (points, kind) => out.lines.push({ points, line: kind });
  const writeBelow = (top, room) => below.forEach((words, i) => text(width / 2, top + 16 + i * 16, 'middle', words, room));

  if (!wide) {
    out.boxes.push({ ...middle, x: 0, y: 0, w: width, h: middleHeight });
    writeBelow(middleHeight, width);
    let y = middleHeight + (below.length ? below.length * 16 + 8 : 0);
    for (const side of ['parents', 'children']) {
      if (!shown[side].length) continue;
      text(0, y + 20, 'start', heads[side], width, 'map-title');
      y += 28;
      const top = y;
      for (const { box, pairs, line: kind } of shown[side]) {
        const lines = [...box.lines, ...pairs];
        const h = lines.length * 16 + 14;
        const at = y + 6 + h / 2;
        out.boxes.push({ ...box, lines, x: 24, y: y + 6, w: width - 24, h });
        // The arrow is at the table pointed at: the neighbour, or up at the head, which names the table in the middle.
        line(side === 'parents' ? [[8, top], [8, at], [24, at]] : [[24, at], [8, at], [8, top]], kind);
        y += h + 6;
      }
    }
    return { ...out, height: y + 4 };
  }

  const clamp = (value, low, high) => Math.min(high, Math.max(low, Math.round(value)));
  const side = clamp(width * 0.2, 110, 170);
  const centre = clamp(width * 0.18, 100, 170);
  const gap = (width - 2 * side - centre) / 2;
  const headHeight = near.parents.length || near.children.length ? 28 : 4;
  const rows = {};
  const tall = {};
  for (const which of ['parents', 'children']) {
    let y = headHeight;
    rows[which] = shown[which].map(entry => {
      const h = entry.box.lines.length > 1 ? 44 : 32;
      const row = Math.max(h + 4, entry.pairs.length * 16 + 6 + h / 2);
      const at = y + row - h / 2 - 2;
      y += row + 6;
      return { ...entry, h, at };
    });
    tall[which] = y - headHeight;
  }
  const both = Math.max(tall.parents, tall.children, middleHeight);
  const middleAt = headHeight + both / 2;
  const left = side + gap;
  const right = left + centre;
  out.boxes.push({ ...middle, x: left, y: middleAt - middleHeight / 2, w: centre, h: middleHeight });
  writeBelow(middleAt + middleHeight / 2, centre + 24);
  for (const which of ['parents', 'children']) {
    const parent = which === 'parents';
    if (rows[which].length) text(parent ? 0 : width, 16, parent ? 'start' : 'end', heads[which], width / 2 - 8, 'map-title');
    const trunk = parent ? left - 16 : right + 16;
    for (const { box, pairs, line: kind, h, at } of rows[which]) {
      out.boxes.push({ ...box, x: parent ? 0 : width - side, y: at - h / 2, w: side, h });
      line(parent ? [[left, middleAt], [trunk, middleAt], [trunk, at], [side, at]]
        : [[width - side, at], [trunk, at], [trunk, middleAt], [right, middleAt]], kind);
      // Beside the flat piece next to the neighbour, where no other line runs.
      pairs.forEach((words, i) => text(parent ? side + 6 : width - side - 6, at - 6 - (pairs.length - 1 - i) * 16,
        parent ? 'start' : 'end', words, gap - 24));
    }
  }
  return { ...out, height: Math.max(headHeight + both, middleAt + middleHeight / 2 + below.length * 16 + 4) + 4 };
}

// The box the focus goes to from box `at` on a key; `at` when there is none that way. Up, Down, Home and End stay in
// a column (narrow, Up and Down walk the one stack); Left and Right go to the column beside.
function tableMapMove(boxes, at, key, wide) {
  const columns = ['parents', 'middle', 'children'];
  const inColumn = side => boxes.flatMap((b, i) => (b.press && b.side === side ? [i] : []));
  const column = boxes[at].side;
  if (key === 'ArrowLeft' || key === 'ArrowRight') {
    const step = key === 'ArrowLeft' ? -1 : 1;
    for (let c = columns.indexOf(column) + step; columns[c]; c += step) {
      const found = inColumn(columns[c]);
      if (found.length) return found[0];
    }
    return at;
  }
  const own = inColumn(column);
  if (key === 'Home') return own[0];
  if (key === 'End') return own.at(-1);
  if (key !== 'ArrowUp' && key !== 'ArrowDown') return at;
  const walk = wide ? own : ['middle', 'parents', 'children'].flatMap(inColumn);
  return walk[walk.indexOf(at) + (key === 'ArrowUp' ? -1 : 1)] ?? at;
}
// ---- end of table map ----

function tableMap(doc, workspace, openTable) {
  if (!doc.tables.length) return null;
  let data = tableMapData(doc);
  let current = tableMapStart(data);
  let trail = []; // the tables before this one, for "Back"
  const pages = { parents: 0, children: 0 };
  let width = 0;
  let drawn = null; // { picture, nodes } as last drawn

  const [searchRow, search] = field('Show a table', { type: 'search', autocomplete: 'off', placeholder: 'Table name' });
  const names = el('datalist', { id: 'table-map-names' });
  search.setAttribute('list', 'table-map-names');
  const status = el('p', { role: 'status', className: 'muted' });
  const canvas = el('div', { className: 'map-picture' });
  const below = el('div', { className: 'map-lists' });
  const same = (list, t) => list.tables.find(x => x.schema === t.schema && x.name === t.name);

  // Off, but still able to keep the focus: a disabled button would drop it.
  const off = (node, is) => node.setAttribute('aria-disabled', String(is));
  const back = button('Back', 'small', null, () => {
    if (!trail.length) return;
    current = trail.pop();
    changed();
  });
  const more = {};
  const pagers = el('div', { className: 'map-pagers' }, ...['parents', 'children'].map(side => {
    const count = el('span', {});
    const turn = (label, step) => button(label, 'small', null, () => {
      const { page, pages: of } = drawn.picture.more[side];
      if (page + step < 0 || page + step >= of) return;
      pages[side] = page + step;
      draw();
    });
    const previous = turn('Previous', -1);
    const next = turn('Next', 1);
    const row = el('div', { className: 'map-more', role: 'group' }, count, previous, next);
    more[side] = { row, count, previous, next };
    return row;
  }));

  // The middle box gets the focus, so that the keys go on from where the person was.
  const focusMiddle = () => drawn?.nodes[drawn.picture.boxes.findIndex(b => b.side === 'middle')]?.focus();
  // The picture is one Tab stop: the box the focus was on last.
  const tabStop = at => drawn.nodes.forEach((node, i) => {
    if (drawn.picture.boxes[i].press) node.setAttribute('tabindex', i === at ? '0' : '-1');
  });

  const choose = table => {
    if (table === current) return;
    trail.push(current);
    current = table;
    changed();
  };
  const press = table => {
    choose(table);
    focusMiddle();
  };

  function draw() {
    if (!width) return;
    const held = drawn?.nodes.indexOf(document.activeElement) ?? -1;
    const picture = tableMapLayout(data, current, width, pages);
    const nodes = picture.boxes.map((b, i) => {
      const node = mapBox(b.x, b.y, b.w, b.h, b.lines, b.kind);
      if (!b.press) return node;
      node.setAttribute('role', 'button');
      node.setAttribute('aria-label', b.label);
      node.setAttribute('tabindex', b.side === 'middle' ? '0' : '-1');
      node.addEventListener('focus', () => tabStop(i));
      if (b.side !== 'middle') node.addEventListener('click', () => press(b.table));
      return node;
    });
    const words = picture.texts.map(t => {
      const node = resultsLabel(t.x, t.y, t.anchor, t.text, t.room);
      if (t.kind) node.setAttribute('class', t.kind);
      return node;
    });
    const svg = resultsSvg('svg', { viewBox: `0 0 ${picture.width} ${picture.height}`, width: picture.width,
      height: picture.height, role: 'group', 'aria-label': `Map of ${tableMapName(data, current)}` },
    ...picture.lines.map(l => mapLine(l.points, l.line)), ...nodes, ...words);
    svg.addEventListener('keydown', event => {
      const at = nodes.indexOf(event.target);
      if (at < 0) return;
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        if (picture.boxes[at].side !== 'middle') press(picture.boxes[at].table);
      } else if (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) {
        event.preventDefault();
        nodes[tableMapMove(picture.boxes, at, event.key, picture.wide)].focus();
      }
    });
    drawn = { picture, nodes };
    canvas.replaceChildren(svg);
    const name = tableMapName(data, current);
    for (const [side, { row, count, previous, next }] of Object.entries(more)) {
      const { page, pages: of, hidden } = picture.more[side];
      const group = side === 'parents' ? `${name} refers to` : `Refer to ${name}`;
      row.hidden = of < 2;
      row.ariaLabel = group;
      count.textContent = `${group}: and ${hidden} more`;
      off(previous, page === 0);
      off(next, page === of - 1);
    }
    // Drawn anew under the focus, after a turned phone: it stays on the box in the same place, else on the middle one.
    if (held < 0) return;
    if (picture.boxes[held]?.press) nodes[held].focus();
    else focusMiddle();
  }

  // The same facts as the picture, every join on every page, for reading and for a screen reader.
  function lists() {
    const near = tableMapNear(data, current);
    const name = tableMapName(data, current);
    const said = pairs => pairs.map(p => `${p.text}, ${p.word}`).join('; ');
    const group = (title, neighbours) => neighbours.length > 0 && el('div', {}, el('h3', {}, title), el('ul', {}, ...neighbours.map(nb => {
      const far = tableMapName(data, nb);
      return el('li', {}, nb.table ? button(far, 'small', null, () => press(nb.table)) : `${far} (not stored)`,
        ` ${said(nb.pairs)}${nb.table?.excluded ? ', Excluded' : ''}`);
    })));
    const none = !near.self.length && !near.parents.length && !near.children.length;
    below.replaceChildren(...[
      el('p', {}, el('strong', {}, name), current.excluded && ' (Excluded)', ': ', current.meaning || 'No description yet'),
      button('Edit description', 'small', 'edit', () => openTable({ schema: current.schema, name: current.name })),
      none && el('p', {}, 'This table has no stored joins.'),
      near.self.length > 0 && el('p', {}, `Refers to itself: ${said(near.self)}`),
      group(`${name} refers to`, near.parents),
      group(`Refer to ${name}`, near.children),
    ].filter(Boolean));
  }

  function render() {
    off(back, !trail.length);
    draw();
    lists();
  }

  function changed() {
    pages.parents = pages.children = 0;
    search.value = '';
    const near = tableMapNear(data, current);
    status.textContent = tableMapSay(tableMapName(data, current), near.parents.length, near.children.length);
    render();
  }

  const fill = () => names.replaceChildren(...[...data.tables].sort(tableMapOrder)
    .map(t => el('option', { value: tableMapName(data, t) })));

  search.addEventListener('keydown', event => {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    const found = tableMapFind(data, search.value);
    if (found) choose(found);
    else status.textContent = 'No table with that name.';
  });
  // A name picked from the suggestions comes without Enter.
  search.addEventListener('change', () => {
    const found = data.tables.find(t => tableMapName(data, t) === search.value);
    if (found) choose(found);
  });

  const one = el('div', {}, el('div', { className: 'map-search' }, searchRow, names, back), status, canvas, pagers, below);
  let all = null; // the diagram of all tables, made when it is first asked for
  const showView = whole => {
    if (whole && !all) {
      all = diagram(data);
      one.after(all.node);
    }
    one.hidden = whole;
    if (all) all.node.hidden = !whole;
    oneButton.setAttribute('aria-pressed', String(!whole));
    allButton.setAttribute('aria-pressed', String(whole));
  };
  const oneButton = button('One table', 'chip', null, () => showView(false));
  const allButton = button('All tables', 'chip', null, () => showView(true));
  const node = el('details', { className: 'card map-card', open: matchMedia('(min-width: 40rem)').matches },
    el('summary', {}, el('h2', {}, 'Table map')),
    el('div', { className: 'map-views', role: 'group', ariaLabel: 'View' }, oneButton, allButton), one);
  showView(false);

  const measure = () => {
    const now = canvas.clientWidth;
    if (!now || now === width) return;
    width = now;
    draw();
  };
  // Also called when the card is first shown or opened, and when a phone is turned.
  // A frame later: drawing changes the height of what is watched.
  new ResizeObserver(() => requestAnimationFrame(measure)).observe(canvas);
  fill();
  render();

  return {
    node,
    show(table) {
      const found = same(data, table);
      if (!found) return;
      node.open = true;
      showView(false);
      measure();
      choose(found);
      focusMiddle();
      node.scrollIntoView({ block: 'start' });
    },
    redraw() {
      const before = data;
      data = tableMapData(doc);
      current = same(data, current) ?? tableMapStart(data);
      trail = trail.map(t => same(data, same(before, t) ?? t)).filter(Boolean);
      fill();
      render();
      all?.redraw(data);
    },
  };
}
