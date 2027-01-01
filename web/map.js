// Shared parts of the pictures of how tables relate; tablemap.js and answermap.js call mapEnd(end, tables),
// mapJoin(join), mapBox(x, y, width, height, lines, kind) and mapLine(points, line). Drawn with resultsSvg of results.js.

// ---- map ----
// One end of a join, `schema.table.column`. Any of the three may hold a dot, so the stored tables say where to cut:
// the longest stored name wins, and one written in the same case before one that differs in case.
// `table` is the stored table, or null when the far end is not stored.
function mapEnd(end, tables) {
  const lower = end.toLowerCase();
  let found = null;
  let score = 0;
  for (const table of tables) {
    const prefix = `${table.schema}.${table.name}.`;
    if (!lower.startsWith(prefix.toLowerCase())) continue;
    const now = prefix.length * 2 + Number(end.startsWith(prefix));
    if (now > score) [found, score] = [table, now];
  }
  if (found) {
    const length = `${found.schema}.${found.name}.`.length;
    return { schema: found.schema, name: found.name, column: end.slice(length), table: found };
  }
  const parts = end.split('.');
  return { schema: parts.length > 2 ? parts[0] : '', name: parts.slice(parts.length > 2 ? 1 : 0, -1).join('.'),
    column: parts.at(-1), table: null };
}

// The word for a join, always written where a line is drawn or listed, and the class of its line (map.css).
function mapJoin(join) {
  if (join.excluded) return { word: 'marked wrong', line: 'map-wrong' };
  if (join.origin === 'fk') return { word: 'foreign key', line: 'map-solid' };
  return join.confirmed ? { word: 'confirmed', line: 'map-solid' } : { word: 'guess', line: 'map-guess' };
}

// A box with its lines of text in the middle. `kind` is a further class: 'map-middle', 'map-gone'.
function mapBox(x, y, width, height, lines, kind) {
  const first = y + height / 2 - (lines.length - 1) * 8 + 5;
  return resultsSvg('g', { class: kind ? `map-box ${kind}` : 'map-box' },
    resultsSvg('rect', { x, y, width, height, rx: 6 }),
    ...lines.map((text, i) => resultsLabel(x + width / 2, first + i * 16, 'middle', text, width - 12)));
}

// A line through `points` ([x, y] each), with its arrow head at the last one, the table pointed at.
// `line` is the class mapJoin() gives. The head is a path of its own: a shared marker would need an id.
function mapLine(points, line) {
  const [[fromX, fromY], [x, y]] = points.slice(-2);
  const length = Math.hypot(x - fromX, y - fromY) || 1;
  const [dx, dy] = [(x - fromX) / length, (y - fromY) / length];
  const corner = side => `${x - 7 * dx - side * 4 * dy} ${y - 7 * dy + side * 4 * dx}`;
  return resultsSvg('g', { class: `map-line ${line}` },
    resultsSvg('path', { d: points.map(([px, py], i) => `${i ? 'L' : 'M'}${px} ${py}`).join('') }),
    resultsSvg('path', { class: 'map-head', d: `M${corner(1)}L${x} ${y}L${corner(-1)}` }));
}
// ---- end of map ----
