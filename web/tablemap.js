// How the tables relate, for "Your tables" (review.js draws it) and the picture of an answer (answermap.js). Only
// working out is here, so that it can be run without a page.

// ---- table map ----
// The functions from here to tableMap() only work things out, so that they can be run without a page.
const tableMapPage = 8; // neighbours shown on one side
const tableMapShownPairs = 3; // column pairs written for one neighbour
const tableMapWide = 592; // room for the picture in a card of 40rem
const tableMapOrder = (a, b) => a.name.localeCompare(b.name) || a.schema.localeCompare(b.schema);

// A copy of what is saved, so that an edit on the screen that is not saved does not reach the map.
function tableMapData(doc) {
  const tables = doc.tables.map(({ schema, name, meaning, excluded, columns }) => ({ schema, name, meaning, excluded,
    columns: columns?.map(c => ({ name: c.name, type: c.type, pk: c.pk })) }));
  const joins = doc.joins.map(({ from, to, origin, confirmed, excluded, kind }) => ({ from, to, origin, confirmed, excluded, kind }));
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

// The columns of one neighbour as its box on the screen says them; a plain key needs no word.
function tableMapHow(pairs) {
  const word = p => (p.word === 'foreign key' ? '' : p.word === 'guess' ? ', a guess' : `, ${p.word}`);
  const said = pairs.slice(0, tableMapShownPairs).map(p => `${p.from} to ${p.to}${word(p)}`);
  if (pairs.length > tableMapShownPairs) said.push(`+${pairs.length - tableMapShownPairs} more`);
  return said;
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
  const note = !nb.table ? 'not stored' : nb.table.excluded ? 'Left out' : null;
  const says = [name, side === 'parents' ? `${tableMapName(data, table)} refers to it` : `refers to ${tableMapName(data, table)}`,
    ...nb.pairs.map(p => `${p.from} to ${p.to}, ${p.word}`), note].filter(Boolean);
  const classes = nb.pairs.map(p => p.line);
  const line = ['map-solid', 'map-guess', 'map-wrong'].find(c => classes.includes(c));
  return {
    box: { side, name, how: [...tableMapHow(nb.pairs), ...(note ? [note] : [])], guess: classes.includes('map-guess'),
      lines: note ? [name, note] : [name], kind: nb.table ? '' : 'map-gone', press: !!nb.table, label: says.join(', '), table: nb.table },
    pairs: tableMapPairLines(nb.pairs),
    line,
  };
}

const tableMapHeads = name => ({ parents: `${name} looks up`, children: `These point to ${name}` });

// The picture of `table` in `width` pixels: its boxes, lines and words, with a place for each. `pages` says which
// eight of each side. Wide, the two sides stand left and right; narrow, everything is one stack.
function tableMapLayout(data, table, width, pages) {
  const near = tableMapNear(data, table);
  const wide = width >= tableMapWide;
  const name = tableMapName(data, table);
  const out = { wide, width, boxes: [], lines: [], texts: [], more: {} };
  const heads = tableMapHeads(name);
  const shown = {};
  for (const side of ['parents', 'children']) {
    const total = near[side].length;
    const count = Math.max(1, Math.ceil(total / tableMapPage));
    const page = Math.min(Math.max(0, pages[side]), count - 1);
    shown[side] = near[side].slice(page * tableMapPage, (page + 1) * tableMapPage)
      .map(nb => tableMapNeighbour(data, table, side, nb));
    out.more[side] = { page, pages: count, hidden: total - shown[side].length };
  }
  const middle = { side: 'middle', name, lines: table.excluded ? [name, 'Left out'] : [name], kind: 'map-middle', press: true,
    label: `${name}, in the middle${table.excluded ? ', Left out' : ''}`, table };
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
  const walk = wide ? own : columns.flatMap(inColumn);
  return walk[walk.indexOf(at) + (key === 'ArrowUp' ? -1 : 1)] ?? at;
}
// ---- end of table map ----


// ---- link words ----
// A link as a person reads it, and the picture of the picked table's links: column to column.
const linkProof = { fk: 'From the database', confirmed: 'You confirmed it', guess: 'Guess' };
const linkShown = 4; // linked tables drawn on one side

// The columns of a composite key arrive one link each: links of the same two tables and standing are one only when
// every column on both sides differs and the columns pointed at are the whole key of their table. Anything else (a
// billing and a shipping address, say) stays a link of its own, with its own buttons.
// `joins` of a group are the places of its links in the document.
function linkGroups(tables, joins) {
  const alike = new Map();
  for (const link of mapResolve(joins, tables).all) {
    const { join, from, to } = link;
    const proof = join.origin === 'fk' ? 'fk' : join.confirmed ? 'confirmed' : 'guess';
    const excluded = !!join.excluded;
    const key = JSON.stringify([from.schema, from.name, to.schema, to.name, proof, excluded]);
    if (!alike.has(key)) alike.set(key, { proof, excluded, links: [] });
    alike.get(key).links.push(link);
  }
  const composite = links => {
    const key = links[0].to.table?.columns.filter(c => c.pk).map(c => c.name) ?? [];
    const to = new Set(links.map(l => l.to.column));
    return to.size === links.length && new Set(links.map(l => l.from.column)).size === links.length
      && key.length === links.length && key.every(name => to.has(name));
  };
  const groups = [...alike.values()].flatMap(({ proof, excluded, links }) => (composite(links) ? [links] : links.map(l => [l])).map(own => ({
    from: own[0].from, to: own[0].to, proof, excluded,
    pairs: own.map(l => ({ from: l.from.column, to: l.to.column })),
    joins: own.map(l => l.at),
    said: own.some(l => l.join.kind === 'one-to-one'),
  })));
  return groups.map(({ said, ...group }) => {
    // The link says so, or its columns are the whole key of their table.
    const key = group.from.table?.columns.filter(c => c.pk).map(c => c.name) ?? [];
    const whole = key.length === group.pairs.length && group.pairs.every(p => key.includes(p.from))
      && new Set(group.pairs.map(p => p.to)).size === group.pairs.length;
    return { ...group, kind: said || whole ? 'one-to-one' : 'many-to-one' };
  });
}

// The links of one table: 'up' where it looks the other up, 'down' where the other points to it, 'self' to itself.
const linksOf = (groups, table) => groups.flatMap(group => {
  const [out, into] = [group.from.table === table, group.to.table === table];
  if (!out && !into) return [];
  return [{ group, side: out && into ? 'self' : out ? 'up' : 'down', far: out ? group.to : group.from }];
});

// One and many rows of a table in words, from a description that says "one row per ..."; else its name.
function linkNoun(end, nameOf) {
  const said = /one row per ([a-z]+(?: line)?)\b/i.exec(end.table?.meaning ?? '')?.[1].toLowerCase();
  const name = nameOf(end);
  if (!said) return { one: `${name} row`, many: `${name} rows` };
  const many = /[^aeiou]y$/.test(said) ? `${said.slice(0, -1)}ies` : /(s|x|ch|sh)$/.test(said) ? `${said}es` : `${said}s`;
  return { one: said, many };
}

function linkSentence({ group, side }, nameOf) {
  const [from, to] = [linkNoun(group.from, nameOf), linkNoun(group.to, nameOf)];
  const [first, second] = side === 'down' ? [to, from] : [from, to];
  if (group.kind === 'one-to-one') return `One ${first.one} → one ${second.one}`;
  return side === 'down' ? `One ${first.one} → many ${second.many}` : `Many ${first.many} → one ${second.one}`;
}

function linkChip({ group, side, far }, nameOf) {
  const kind = group.kind === 'one-to-one' ? 'one to one' : side === 'down' ? 'one to many' : 'many to one';
  const note = group.excluded ? ' · not used' : group.proof === 'guess' ? ' · guess' : '';
  return `${side === 'down' ? '←' : '→'} ${nameOf(far)} · ${kind}${note}`;
}

const columnKind = (column, linked) => (column.pk ? 'key' : linked ? 'link' : /^(date|time)/i.test(column.type) ? 'date'
  : /^(?!interval)(tiny|small|medium|big)?(int|serial|numeric|number|decimal|float|double|real|money)/i.test(column.type) ? 'number' : 'text');

// The picture of `table` in `width` pixels. Wide, the tables it looks up stand left and those that point to it right;
// narrow, above and below, with the lines down the edges. At the "many" end a line has a crow's foot, else one bar.
function linkPicture(groups, table, width, nameOf) {
  const all = linksOf(groups, table).filter(l => !l.group.excluded && l.side !== 'self');
  const shown = { parents: all.filter(l => l.side === 'up').slice(0, linkShown), children: all.filter(l => l.side === 'down').slice(0, linkShown) };
  const own = l => l.group.pairs.map(p => (l.side === 'up' ? p.from : p.to));
  const theirs = l => l.group.pairs.map(p => (l.side === 'up' ? p.to : p.from));
  const mine = [...new Set([...shown.parents, ...shown.children].flatMap(own))];
  if (!mine.length && table.columns.length) mine.push(table.columns[0].name);
  const head = 28;
  const line = 28;
  const between = 10;
  const label = (of, name) => (of?.columns.find(c => c.name === name)?.pk ? `${name} (key)` : name);
  const tallOf = rows => head + rows * line;
  const wide = width >= 440;
  const side = wide ? Math.min(190, Math.floor((width - 2 * 44) / 3)) : width - 72;
  const middle = wide ? Math.min(190, width - 2 * side - 2 * 44) : width - 72;
  const out = { width, height: 0, boxes: [], lines: [], marks: [], captions: [], more: all.length - shown.parents.length - shown.children.length };
  const heights = list => list.reduce((sum, l) => sum + tallOf(theirs(l).length) + between, -between);
  const centreHeight = tallOf(mine.length);
  const both = Math.max(centreHeight, heights(shown.parents), heights(shown.children));
  const name = nameOf({ schema: table.schema, name: table.name });
  const top = wide ? (both - centreHeight) / 2 : shown.parents.length ? heights(shown.parents) + 30 : 0;
  const centre = { x: wide ? (width - middle) / 2 : 36, y: top, w: middle, h: centreHeight, side: 'middle', name,
    rows: mine.map(c => label(table, c)), press: true, table };
  out.boxes.push(centre);
  const rowAt = (box, i) => box.y + head + i * line + line / 2;
  for (const which of ['parents', 'children']) {
    const list = shown[which];
    if (!list.length) continue;
    const parents = which === 'parents';
    let y = wide ? (both - heights(list)) / 2 : parents ? 0 : centre.y + centre.h + 30;
    for (const l of list) {
      const columns = theirs(l);
      const box = { x: !wide ? 36 : parents ? 0 : width - side, y, w: side, h: tallOf(columns.length), side: which,
        name: nameOf(l.far), rows: columns.map(c => label(l.far.table, c)), press: !!l.far.table, table: l.far.table };
      out.boxes.push(box);
      y += box.h + between;
      const one = l.group.kind === 'one-to-one';
      own(l).forEach((column, i) => {
        const a = { x: wide && !parents ? centre.x + centre.w : centre.x, y: rowAt(centre, mine.indexOf(column)), dir: wide && !parents ? 1 : -1 };
        const b = { x: wide && parents ? box.x + box.w : box.x, y: rowAt(box, i), dir: wide && parents ? 1 : -1 };
        if (!wide && !parents) [a.x, a.dir, b.x, b.dir] = [centre.x + centre.w, 1, box.x + box.w, 1];
        const [p, q] = [a.x + 16 * a.dir, b.x + 16 * b.dir];
        // Narrow, the line runs down the free edge of its side.
        const edge = parents ? 8 : width - 8;
        const d = wide ? `M${p} ${a.y}C${(p + q) / 2} ${a.y} ${(p + q) / 2} ${b.y} ${q} ${b.y}`
          : `M${p} ${a.y}H${edge + (parents ? 8 : -8)}Q${edge} ${a.y} ${edge} ${a.y + (b.y > a.y ? 8 : -8)}`
            + `V${b.y - (b.y > a.y ? 8 : -8)}Q${edge} ${b.y} ${edge + (parents ? 8 : -8)} ${b.y}H${q}`;
        out.lines.push({ d, guess: l.group.proof === 'guess' });
        // The "many" end is the end of the table that holds the key, unless one to one.
        out.marks.push({ ...a, many: !one && parents }, { ...b, many: !one && !parents });
      });
    }
  }
  const bottom = Math.max(...out.boxes.map(b => b.y + b.h));
  if (wide) {
    if (shown.parents.length) out.captions.push({ x: 0, y: bottom + 20, anchor: 'start', text: `${name} looks up` });
    if (shown.children.length) out.captions.push({ x: width, y: bottom + 20, anchor: 'end', text: `point to ${name}` });
    out.height = bottom + (out.captions.length ? 28 : 2);
  } else out.height = bottom + 2;
  return out;
}

// The end of a line on a box: a crow's foot for "many", else one bar.
const linkMark = ({ x, y, dir, many }) => (many ? `M${x} ${y - 7}L${x + 16 * dir} ${y}L${x} ${y + 7}M${x} ${y}h${16 * dir}`
  : `M${x + 7 * dir} ${y - 7}v14M${x + 12 * dir} ${y - 7}v14M${x} ${y}h${16 * dir}`);
// ---- end of link words ----
