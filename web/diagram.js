// The map of all tables (review.js shows it in "See all links"): each table a box with its columns, each link a line from
// column to column. `data` is what tableMapData() keeps, `start` gives the table picked on the screen. `onPick` is told what
// was pressed: { table }, { joins } (their places in the document) or null, and with
// `true` that the map itself picked where to start. Returns { node, redraw(data) }.

// ---- diagram ----
// The functions from here to diagram() only work things out, so that they can be run without a page.
const diagramLimit = 100; // tables drawn at most
const diagramAll = 12; // up to this many tables, a box lists every column; more, only its keys and link columns
const diagramBox = { w: 280, head: 34, row: 28, across: 150, down: 24, edge: 24, most: 14 };
const diagramStack = 12; // boxes under one another; a longer column goes on in the next one
const diagramKinds = ['map-solid', 'map-guess', 'map-wrong'];
const diagramClosest = 2; // screen pixels for one of the picture, at the most
const diagramStep = 1.25; // one press of a zoom button or key
const diagramReadable = 0.75; // below this share of full size the names cannot be read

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
    for (const entry of data.of.get(table) ?? []) {
      const { join, from, to } = entry;
      // Each join is met here once more at its other table; it is taken at the one that holds the key.
      if (from.table !== table || !at.has(to.table)) continue;
      const b = at.get(to.table);
      const key = a * tables.length + b;
      if (!links.has(key)) links.set(key, { a, b, pairs: [] });
      // "One" at both ends when the link says so, or its column is the whole key of its table.
      const keys = table.columns?.filter(c => c.pk) ?? [];
      const one = join.kind === 'one-to-one' || (keys.length === 1 && keys[0].name === from.column);
      links.get(key).pairs.push({ from: from.column, to: to.column, text: `${from.column} → ${to.column}`, one, at: entry.at,
        ...mapJoin(join) });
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

// The columns written in a table's box: all of them, or only its keys and the columns a link starts or ends at.
function diagramRows(data, table, all) {
  const ends = new Set();
  for (const { from, to } of data.of.get(table) ?? []) {
    if (from.table === table) ends.add(from.column);
    if (to.table === table) ends.add(to.column);
  }
  const columns = table.columns ?? [];
  const wanted = c => c.pk || ends.has(c.name);
  const shown = all && columns.length <= diagramBox.most ? columns : columns.filter(wanted);
  const rows = shown.map(c => ({ name: c.name, type: c.type ?? '', kind: c.pk ? 'key' : ends.has(c.name) ? 'link' : '' }));
  if (all && shown.length < columns.length) rows.push({ name: `+${columns.length - shown.length} more columns`, type: '', kind: 'rest' });
  return rows;
}

// The places of the boxes and lines for `tables` (sorted by name): columns by the direction of the keys, each column in
// the order of the tables referred to, and the tables without any join in a grid below. Each pair of columns has its own
// line, from row to row. The same input gives the same picture, and no box lies over another.
function diagramLayout(data, tables) {
  const { w, head, row, across, down, edge } = diagramBox;
  const links = diagramLinks(data, tables);
  const column = diagramColumns(tables.length, links);
  const alone = tables.map(t => !data.of.get(t)?.length);
  // A table that only is referred to stands just left of the first that refers to it, so that the lines stay short.
  const drawn = links.filter(l => l.a !== l.b && l.line !== 'map-wrong');
  const refers = new Set(drawn.map(l => l.a));
  tables.forEach((_, i) => {
    const users = drawn.filter(l => l.b === i).map(l => column[l.a]);
    if (!refers.has(i) && users.length) column[i] = Math.max(0, Math.min(...users) - 1);
  });
  const columns = [];
  tables.forEach((_, i) => {
    if (!alone[i]) (columns[column[i]] ??= []).push(i);
  });
  const targets = tables.map(() => []);
  for (const { a, b } of links) if (column[b] < column[a]) targets[a].push(b);

  const every = tables.length <= diagramAll;
  const boxes = tables.map((table, i) => {
    const rows = diagramRows(data, table, every);
    return { table, name: tableMapName(data, table), x: 0, y: 0, w, h: head + rows.length * row, rows, at: i };
  });
  let bottom = edge;
  const stacks = [];
  // A column can be empty when a table in it was filtered to the grid below; it takes no room.
  for (const whole of columns) {
    if (!whole) continue;
    const place = new Map(whole.map(i => {
      const ys = targets[i].map(j => boxes[j].y);
      return [i, ys.length ? ys.reduce((sum, y) => sum + y, 0) / ys.length : Number.MAX_SAFE_INTEGER];
    }));
    whole.sort((x, y) => place.get(x) - place.get(y) || x - y);
    for (let from = 0; from < whole.length; from += diagramStack) {
      const list = whole.slice(from, from + diagramStack);
      let y = edge;
      for (const i of list) {
        boxes[i].x = edge + stacks.length * (w + across);
        boxes[i].y = y;
        y += boxes[i].h + down;
      }
      stacks.push({ list, end: y - down });
      bottom = Math.max(bottom, y - down);
    }
  }
  // The shorter columns stand in the middle of the tallest.
  for (const { list, end } of stacks) for (const i of list) boxes[i].y += Math.round((bottom - end) / 2);

  const placed = stacks.length;
  let width = placed ? 2 * edge + placed * (w + across) - across : 0;
  const heads = [];
  const grid = tables.flatMap((_, i) => (alone[i] ? [i] : []));
  if (grid.length) {
    let y = (placed ? bottom + 2 * down : edge) + 12;
    const inRow = Math.max(placed ? 1 : 0, Math.floor((width - 2 * edge + down) / (w + down)), Math.min(4, grid.length));
    heads.push({ x: edge, y: y - 12, text: 'No joins' });
    for (let from = 0; from < grid.length; from += inRow) {
      const line = grid.slice(from, from + inRow);
      line.forEach((i, n) => {
        boxes[i].x = edge + n * (w + down);
        boxes[i].y = y;
      });
      bottom = y + Math.max(...line.map(i => boxes[i].h));
      y = bottom + down;
    }
    width = Math.max(width, 2 * edge + inRow * (w + down) - down);
  }

  const rowAt = (box, name) => {
    const at = box.rows.findIndex(r => r.name === name);
    return box.y + (at < 0 ? head / 2 : head + at * row + row / 2);
  };
  const lines = links.map(link => {
    const from = boxes[link.a];
    const to = boxes[link.b];
    const pairs = link.pairs.map(pair => {
      const [start, end] = [rowAt(from, pair.from), rowAt(to, pair.to)];
      const right = from.x + w;
      let points;
      if (link.a !== link.b && from.x > to.x) {
        points = [[from.x, start], [from.x - across / 2, start], [to.x + w + across / 2, end], [to.x + w, end]];
      } else if (from.x < to.x) {
        points = [[right, start], [right + across / 2, start], [to.x - across / 2, end], [to.x, end]];
      } else {
        // The same column (a circle of keys) or the same table: round by the right side.
        const side = right + across / 3;
        points = [[right, start], [side, start], [side, end], [to.x + w, end]];
      }
      return { ...pair, points };
    });
    return { a: link.a, b: link.b, line: link.line, pairs, points: pairs[0].points };
  });

  return { width, height: bottom + edge, boxes, lines, heads };
}

// What stands out when the table at `chosen` is chosen: it, its lines and their other ends.
function diagramMarks(picture, chosen) {
  const boxes = new Set([chosen]);
  const lines = new Set();
  picture.lines.forEach((line, i) => {
    if (line.a !== chosen && line.b !== chosen) return;
    lines.add(i);
    boxes.add(line.a).add(line.b);
  });
  return { boxes, lines };
}

const diagramSay = (tables, joins) => `${tables} ${tables === 1 ? 'table' : 'tables'} and ${joins} `
  + `${joins === 1 ? 'join' : 'joins'} shown.`;
const diagramOver = total => `${total} tables. Choose a schema or search to show ${diagramLimit} or fewer.`;
// Zoom and drag change only the viewBox. A view is { x, y, w, h } of the picture, `area` the picture's { width, height }
// and `frame` the size in screen pixels of the element it is shown in; the view keeps the shape of the frame.

// The whole picture, in the middle, and never larger than it is drawn.
function diagramFit(area, frame) {
  const scale = Math.min(frame.width / area.width, frame.height / area.height, 1);
  const [w, h] = [frame.width / scale, frame.height / scale];
  return { x: (area.width - w) / 2, y: (area.height - h) / 2, w, h };
}

// The middle of the view stays on the picture, so that it cannot be dragged out of sight.
function diagramHold({ x, y, w, h }, area) {
  const held = (at, size, most) => Math.min(Math.max(at, -size / 2), most - size / 2);
  return { x: held(x, w, area.width), y: held(y, h, area.height), w, h };
}

const diagramPan = (view, dx, dy, area) => diagramHold({ ...view, x: view.x + dx, y: view.y + dy }, area);

// Closer by `factor` (below 1, further), with `at` (a point of the picture) staying under the finger or mouse.
function diagramZoom(view, factor, area, frame, at = { x: view.x + view.w / 2, y: view.y + view.h / 2 }) {
  const widest = diagramFit(area, frame).w * diagramStep;
  const w = Math.min(Math.max(view.w / factor, frame.width / diagramClosest), widest);
  const by = w / view.w;
  return diagramHold({ x: at.x - (at.x - view.x) * by, y: at.y - (at.y - view.y) * by, w, h: view.h * by }, area);
}

// The view after a key, or null when the key is not one of the picture's.
function diagramKey(view, key, area, frame) {
  const step = view.w / 8;
  const moves = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
  if (moves[key]) return diagramPan(view, ...moves[key], area);
  if (key === '+' || key === '=') return diagramZoom(view, diagramStep, area, frame);
  if (key === '-') return diagramZoom(view, 1 / diagramStep, area, frame);
  return key === '0' ? diagramFit(area, frame) : null;
}

// A turn of the wheel, or a pinch on a touch pad, as a zoom factor.
const diagramWheel = delta => Math.exp(-Math.max(-25, Math.min(25, delta)) / 100);

// One finger or the mouse drags; two fingers drag and zoom. `before` and `after` are their places in the frame.
function diagramGesture(view, before, after, area, frame) {
  const middle = points => ({ x: (points[0].x + points.at(-1).x) / 2, y: (points[0].y + points.at(-1).y) / 2 });
  const apart = points => Math.hypot(points[0].x - points.at(-1).x, points[0].y - points.at(-1).y);
  const [from, to] = [middle(before), middle(after)];
  const scale = view.w / frame.width;
  const moved = diagramPan(view, (from.x - to.x) * scale, (from.y - to.y) * scale, area);
  if (before.length < 2 || !apart(before) || !apart(after)) return moved;
  return diagramZoom(moved, apart(after) / apart(before), area, frame,
    { x: moved.x + to.x * scale, y: moved.y + to.y * scale });
}

// The view with `box` in its middle, close enough to read the names.
function diagramCentre(view, box, area, frame) {
  const w = Math.min(view.w, frame.width);
  const h = w * frame.height / frame.width;
  return diagramHold({ x: box.x + box.w / 2 - w / 2, y: box.y + box.h / 2 - h / 2, w, h }, area);
}
// Where the picture starts: the whole of it (null) while its names can be read fitted, else full size on `box`.
function diagramStart(area, frame, box) {
  const fit = diagramFit(area, frame);
  return !box || frame.width / fit.w >= diagramReadable ? null : diagramCentre(fit, box, area, frame);
}
// ---- end of diagram ----

function diagram(data, start, onPick) {
  let shown = null; // what diagramShown() gave
  let picture = null;
  let chosen = null; // a table
  let chosenLine = null; // its place in picture.lines; not both
  let svg = null;
  let view = null; // the part of the picture in sight; null means the whole of it, fitted
  let fresh = true; // drawn and not yet seen: where it starts is still to be chosen
  let wide = false;
  let open = false; // in a narrow card the picture is shown only when asked for

  const [schemaRow, schema] = select('Schema', [['', 'All schemas']], '');
  const [searchRow, search] = field('Search tables', { type: 'search', autocomplete: 'off', placeholder: 'Table name' });
  const [nearRow, near] = check('Also show the tables they join to', false);
  const status = el('p', { role: 'status', className: 'muted diagram-status' });
  const help = info(['Solid line: foreign key or confirmed. Dashed: guess. A link marked wrong is not drawn. '
    + 'A crow\'s foot marks the many end, two bars the one end. Press a table or a line to read its links.',
  'Drag to move. Arrows move, + and - zoom, 0 fits. Ctrl or Command with the wheel zooms.']);
  help.lastChild.id = 'diagram-about';
  const frame = el('div', { className: 'diagram-frame' });
  // The buttons work from the view as it stands.
  const tool = (sign, label, press) => {
    const node = button(sign, 'small diagram-tool', null, press);
    node.ariaLabel = label;
    node.title = label;
    return node;
  };
  const zoom = key => () => turn((now, area, size) => diagramKey(now, key, area, size));
  const fit = tool('Fit', 'Fit', () => {
    view = null;
    fresh = false;
    look();
  });
  const tools = el('div', { className: 'diagram-tools', role: 'group', ariaLabel: 'Zoom' },
    tool('+', 'Zoom in', zoom('+')), tool('−', 'Zoom out', zoom('-')), fit);
  const canvas = el('div', { className: 'diagram-canvas' }, frame);
  const opener = button('Show diagram', 'small', null, () => {
    open = !open;
    place();
  });
  const body = el('div', { className: 'diagram-body' }, opener, canvas);
  const node = el('div', { className: 'diagram' },
    el('div', { className: 'diagram-filters' }, schemaRow, searchRow, nearRow, status, tools, help), body);

  const chosenAt = () => picture.boxes.findIndex(b => b.table === chosen);
  // The size of the picture's element, null while it is not on the screen.
  const size = () => {
    const rect = svg?.getBoundingClientRect();
    return rect?.width && rect.height ? rect : null;
  };
  const now = area => (view ? { ...view, h: view.w * area.height / area.width } : diagramFit(picture, area));

  // Puts the view into the viewBox.
  function look() {
    const area = size();
    if (!area) return;
    if (fresh) {
      fresh = false;
      // Too big to read fitted: it starts on the picked table, with the tables it joins to standing out.
      const table = chosen ?? start?.();
      const box = picture.boxes.find(b => b.table === table) ?? picture.boxes[0];
      view = diagramStart(picture, area, box);
      if (view) {
        // No room is wasted left of the picture or above it.
        view = { ...view, x: Math.max(view.x, 0), y: Math.max(view.y, 0) };
        chosen = box.table;
        chosenLine = null;
        mark();
        onPick?.({ table: chosen }, true);
      }
    }
    const { x, y, w, h } = now(area);
    svg.setAttribute('viewBox', `${x} ${y} ${w} ${h}`);
  }

  function turn(change) {
    const area = size();
    if (!area) return;
    view = change(now(area), picture, area) ?? view;
    look();
  }

  // Wide, the picture is shown at once; narrow, it is opened with a button, and the page scrolls round it.
  function place() {
    opener.hidden = wide;
    opener.textContent = open ? 'Hide diagram' : 'Show diagram';
    opener.setAttribute('aria-expanded', String(open));
    canvas.hidden = !wide && !open;
    tools.hidden = canvas.hidden;
    look();
  }

  // The chosen table's or line's ends stand out and the rest fade.
  function mark() {
    if (!svg) return;
    const at = chosenAt();
    const line = picture.lines[chosenLine];
    const marks = line ? { lines: new Set([chosenLine]), boxes: new Set([line.a, line.b]) }
      : at < 0 ? null : diagramMarks(picture, at);
    svg.classList.toggle('diagram-picked', !!marks);
    svg.querySelectorAll('.map-line').forEach((n, i) => n.classList.toggle('diagram-on', !!marks?.lines.has(i)));
    svg.querySelectorAll('.map-box').forEach((n, i) => {
      n.classList.toggle('diagram-on', !!marks?.boxes.has(i));
      n.classList.toggle('map-middle', i === at);
      n.setAttribute('aria-pressed', String(i === at));
    });
  }

  function choose(table) {
    chosen = table === chosen ? null : table;
    chosenLine = null;
    mark();
    if (chosen) {
      const ends = tableMapNear(data, chosen);
      status.textContent = tableMapSay(tableMapName(data, chosen), ends.parents.length, ends.children.length);
    } else {
      status.textContent = 'No table chosen.';
    }
    onPick?.(chosen ? { table: chosen } : null);
  }

  function chooseLine(i) {
    chosen = null;
    chosenLine = i;
    mark();
    onPick?.({ joins: picture.lines[i].pairs.map(p => p.at) });
  }

  // Drag with the mouse or a finger, zoom with two fingers, the wheel with Ctrl or Command, and the keys.
  function moves(target) {
    const points = new Map(); // pointer -> its place in the frame
    let dragged = false;
    const at = event => {
      const rect = target.getBoundingClientRect();
      return { x: event.clientX - rect.left, y: event.clientY - rect.top };
    };
    const lift = event => points.delete(event.pointerId);
    target.addEventListener('pointerdown', event => {
      if (event.button !== 0 || points.size > 1) return;
      if (!points.size) dragged = false;
      points.set(event.pointerId, at(event));
    });
    target.addEventListener('pointermove', event => {
      const old = points.get(event.pointerId);
      if (!old) return;
      const here = at(event);
      // A press that shakes a little is still a press.
      if (!dragged && points.size === 1 && Math.hypot(here.x - old.x, here.y - old.y) < 5) return;
      dragged = true;
      target.setPointerCapture(event.pointerId);
      const before = [...points.values()];
      points.set(event.pointerId, here);
      turn((from, area, frameSize) => diagramGesture(from, before, [...points.values()], area, frameSize));
    });
    target.addEventListener('pointerup', lift);
    target.addEventListener('pointercancel', lift);
    target.addEventListener('pointerleave', event => {
      if (!target.hasPointerCapture(event.pointerId)) lift(event);
    });
    // The end of a drag over a box is not a choice.
    target.addEventListener('click', event => {
      if (dragged) event.stopPropagation();
    }, true);
    target.addEventListener('wheel', event => {
      if (!event.ctrlKey && !event.metaKey) return; // the page scrolls
      event.preventDefault();
      const { x, y } = at(event);
      turn((from, area, frameSize) => diagramZoom(from, diagramWheel(event.deltaY), area, frameSize,
        { x: from.x + x * from.w / frameSize.width, y: from.y + y * from.h / frameSize.height }));
    }, { passive: false });
    target.addEventListener('keydown', event => {
      if (event.ctrlKey || event.metaKey || event.altKey) return; // the browser's own keys
      if (event.key === 'Escape' && (chosen || chosenLine !== null)) {
        event.preventDefault();
        chosenLine = null;
        choose(chosen);
        return;
      }
      const area = size();
      if (!area || !diagramKey(diagramFit(picture, area), event.key, picture, area)) return;
      event.preventDefault();
      turn((from, whole, frameSize) => diagramKey(from, event.key, whole, frameSize));
    });
  }

  function lineNode(line, i) {
    const group = resultsSvg('g', { class: `map-line ${line.line}` });
    for (const pair of line.pairs) {
      if (pair.line === 'map-wrong') continue;
      const [a, p, q, b] = pair.points;
      const d = `M${a}C${p} ${q} ${b}`;
      group.append(
        resultsSvg('path', { d }),
        resultsSvg('path', { class: 'map-head', d: linkMark({ x: a[0], y: a[1], dir: Math.sign(p[0] - a[0]), many: !pair.one }) }),
        resultsSvg('path', { class: 'map-head', d: linkMark({ x: b[0], y: b[1], dir: Math.sign(q[0] - b[0]), many: false }) }),
        resultsLabel(a[0] + 22 * Math.sign(p[0] - a[0]), a[1] - 9, 'middle', pair.one ? '1' : 'many', 60),
        resultsLabel(b[0] + 22 * Math.sign(q[0] - b[0]), b[1] - 9, 'middle', '1', 60),
        resultsSvg('path', { class: 'diagram-hit', d }));
    }
    group.addEventListener('click', () => chooseLine(i));
    return group;
  }

  function boxNode(b, i) {
    const { head, row } = diagramBox;
    const group = mapBox(b.x, b.y, b.w, b.h, [], '');
    group.setAttribute('role', 'button');
    group.setAttribute('tabindex', 0);
    group.setAttribute('aria-label', `${b.name}: show its links`);
    const title = resultsLabel(b.x + 12, b.y + 22, 'start', b.name, (b.w - 24) * .86);
    title.setAttribute('class', 'diagram-name');
    group.append(resultsSvg('path', { class: 'diagram-head', d: `M${b.x} ${b.y + head}v${6 - head}q0 -6 6 -6h${b.w - 12}q6 0 6 6v${head - 6}z` }), title);
    b.rows.forEach((column, n) => {
      const top = b.y + head + n * row;
      group.append(resultsSvg('path', { class: 'diagram-rule', d: `M${b.x} ${top}h${b.w}` }));
      if (yourTablesIcons[column.kind]) {
        group.append(resultsSvg('path', { class: 'diagram-sign', d: yourTablesIcons[column.kind],
          transform: `translate(${b.x + 8} ${top + 7}) scale(.6)` }));
      }
      const name = resultsLabel(b.x + 28, top + 19, 'start', column.name, (column.type ? b.w - 150 : b.w - 36) * .86);
      const type = resultsLabel(b.x + b.w - 10, top + 19, 'end', column.type, 112);
      type.setAttribute('class', 'diagram-type');
      group.append(name, column.type && type);
    });
    group.addEventListener('click', () => choose(b.table));
    group.addEventListener('keydown', event => {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      event.preventDefault();
      choose(b.table);
    });
    // Reached by the keyboard out of sight, it is brought into the middle.
    group.addEventListener('focus', () => {
      const area = size();
      if (!area || !group.matches(':focus-visible')) return;
      const at = now(area);
      if (b.x < at.x || b.y < at.y || b.x + b.w > at.x + at.w || b.y + b.h > at.y + at.h) {
        turn((from, whole, frameSize) => diagramCentre(from, b, whole, frameSize));
      }
    });
    return group;
  }

  function draw() {
    svg = resultsSvg('svg', { viewBox: `0 0 ${picture.width} ${picture.height}`, role: 'application', tabindex: 0,
      'aria-label': 'Diagram of all tables', 'aria-describedby': 'diagram-about' },
    ...picture.lines.map(lineNode),
    ...picture.boxes.map(boxNode),
    ...picture.heads.map(head => {
      const words = resultsLabel(head.x, head.y, 'start', head.text, picture.width);
      words.setAttribute('class', 'map-title');
      return words;
    }));
    moves(svg);
    frame.replaceChildren(svg);
  }

  // Reads the filters and draws anew.
  function show() {
    shown = diagramShown(data, { schema: schema.value, search: search.value, near: near.checked });
    body.hidden = shown.over || !shown.total;
    svg = picture = view = chosenLine = null;
    fresh = true;
    if (body.hidden) {
      frame.replaceChildren();
      status.textContent = shown.over ? diagramOver(shown.total) : 'No table matches.';
      return;
    }
    if (!shown.tables.includes(chosen)) chosen = null;
    picture = diagramLayout(data, shown.tables);
    draw();
    status.textContent = diagramSay(shown.tables.length, picture.lines.reduce((sum, l) => sum + l.pairs.length, 0));
    mark();
    look();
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
  // Also called when the view is first shown, and when a phone is turned. A frame later: this changes the height.
  new ResizeObserver(() => requestAnimationFrame(() => {
    if (!node.clientWidth) return;
    wide = node.clientWidth >= tableMapWide || matchMedia('(min-width: 80rem)').matches;
    place();
  })).observe(node);
  // The frame has a size once it is shown.
  new ResizeObserver(() => requestAnimationFrame(look)).observe(frame);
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
