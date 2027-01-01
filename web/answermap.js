// The answer map in "Used in this answer" (map.js draws). usedInAnswer() in names.js calls answerMapKey(sql, doc) and
// answerMap(tables, sql, doc): `tables` as namedInSql() gives them, `sql` the text now in the editor, `doc` the
// knowledge document. The key is a string of all that changes the map besides the names and the stored joins.
// ---- answer map ----
function answerMapKey(sql, doc) {
  return JSON.stringify(sqlJoinPairs(sql, doc));
}

// With more tables than this the rows are listed and not drawn.
const answerMapMost = 8;

// The joins of each document with their ends resolved, kept while the document and its list of joins are the same.
// A mark set on a join is read from the join itself.
const answerMapKept = new WeakMap();

function answerMapJoins(doc) {
  let kept = answerMapKept.get(doc);
  if (!kept || kept.joins !== doc.joins) {
    const known = [...(doc.tables ?? []), ...(doc.views ?? [])];
    kept = { joins: doc.joins, known, ...mapResolve(doc.joins ?? [], known) };
    answerMapKept.set(doc, kept);
  }
  return kept;
}

// What the map says, or null for fewer than two tables: a row for each stored join between the named tables, the
// tables with no stored join to another of them, and the sentences. A join that is not stored is never a row.
function answerMapFacts(tables, sql, doc) {
  if (tables.length < 2) return null;
  const items = tables.map(t => t.item);
  const idOf = t => `${t.schema}.${t.name}`;
  const named = new Set(items.map(idOf));
  const label = t => (items.filter(i => same(i.name, t.name)).length > 1 ? idOf(t) : t.name);
  const key = end => `${idOf(end)}.${end.column}`.toLowerCase();
  const either = (a, b) => [key(a), key(b)].sort().join('\n');

  const { known, of } = answerMapJoins(doc);
  // Only the joins of the named tables are looked at, then put back in the stored order.
  const touching = new Set(known.filter(t => named.has(idOf(t))).flatMap(t => of.get(t) ?? []));
  const stored = [...touching].sort((a, b) => a.at - b.at).map(({ join, from, to }) => ({ join, ends: [from, to] }))
    .filter(({ ends }) => ends.every(end => end.table && named.has(idOf(end.table))));
  // null: which joins the SQL uses could not be read.
  const pairs = sqlJoinPairs(sql, doc);
  const used = new Set(pairs?.map(([a, b]) => either(a, b)));

  const rows = stored.map(({ join, ends }) => {
    const [from, to] = ends;
    const { word, line } = mapJoin(join);
    const mark = !pairs ? '' : used.has(either(from, to)) ? 'used here' : 'not used here';
    const [fromName, toName] = [label(from), label(to)];
    return { from: fromName, to: toName, columns: `${from.column} → ${to.column}`, word, line, used: mark,
      text: [`${fromName}.${from.column} → ${toName}.${to.column}`, word, mark].filter(Boolean).join(', ') };
  });

  const joined = new Set(stored.filter(({ ends }) => idOf(ends[0].table) !== idOf(ends[1].table))
    .flatMap(({ ends }) => ends.map(end => idOf(end.table))));
  const alone = items.filter(item => !joined.has(idOf(item)))
    .map(item => ({ name: label(item), text: `${label(item)}: No stored join to the other tables here.` }));

  const notes = [];
  if (!pairs) {
    if (rows.length) notes.push('These are the stored joins. Which of them this SQL uses could not be read.');
  } else {
    const storedPairs = new Set(stored.map(({ ends }) => either(...ends)));
    const missing = new Map(pairs.filter(([a, b]) => !storedPairs.has(either(a, b))).map(pair => [either(...pair), pair]));
    for (const [a, b] of missing.values()) {
      notes.push(`The SQL also joins ${label(a)}.${a.column} to ${label(b)}.${b.column}. That join is not stored.`);
    }
  }
  return { rows, alone, notes, picture: tables.length <= answerMapMost };
}

// A picture of one shape ('wide' or 'tall', of which answermap.css shows one). The list says the same in words.
function answerMapSvg(shape, width, height, ...parts) {
  return resultsSvg('svg', { class: shape, width, height, viewBox: `0 0 ${width} ${height}`, 'aria-hidden': 'true' }, ...parts);
}

// A row lying: box, line with the columns above and the words below, box. And standing, for a narrow card.
function answerMapRow({ from, to, columns, word, line, used }) {
  const words = [word, used].filter(Boolean).join(', ');
  return el('div', { className: used === 'not used here' ? 'answermap-row answermap-unused' : 'answermap-row' },
    answerMapSvg('answermap-wide', 520, 52,
      mapBox(1, 11, 150, 30, [from]), mapLine([[151, 26], [369, 26]], line), mapBox(369, 11, 150, 30, [to]),
      resultsLabel(260, 18, 'middle', columns, 210), resultsLabel(260, 43, 'middle', words, 210)),
    answerMapSvg('answermap-tall', 262, 120,
      mapBox(1, 1, 260, 30, [from]), mapLine([[24, 31], [24, 89]], line), mapBox(1, 89, 260, 30, [to]),
      resultsLabel(36, 55, 'start', columns, 224), resultsLabel(36, 73, 'start', words, 224)));
}

// Returns the map as one element, or nothing when there is none. Called again after a join is marked.
function answerMap(tables, sql, doc) {
  const facts = answerMapFacts(tables, sql, doc);
  if (!facts) return null;
  const { rows, alone, notes, picture } = facts;
  return el('div', { className: 'answermap' },
    el('h3', {}, 'How these tables join'),
    picture && el('div', {}, ...rows.map(answerMapRow),
      ...alone.map(({ name }) => el('div', { className: 'answermap-row' },
        answerMapSvg('answermap-alone', 152, 32, mapBox(1, 1, 150, 30, [name]))))),
    el('ul', {}, ...[...rows, ...alone].map(entry => el('li', {}, entry.text))),
    ...notes.map(note => el('p', { className: 'muted' }, note)));
}
// ---- end of answer map ----
