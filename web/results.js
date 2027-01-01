// Download, copy and chart: resultTable() in answer.js calls resultTools() with each drawn result.
// Only the rows already on the screen are used.

// A spreadsheet reads a cell that starts like this as a formula, also after spaces. A plain number stays a number.
const resultsFormula = /^\s*[=+\-@＝＋－＠]|^ *[\t\r]/;
// The same signs after a separator inside a cell: a spreadsheet that splits on ";", or a paste that does not read the
// quotes, starts a new cell there.
const resultsInner = /([;\t\r\n][^\S\t\r\n]*)([=+\-@＝＋－＠])/g;
const resultsNumber = /^-?\d+(\.\d+)?([eE][+-]?\d+)?$/;
const resultsText = value => {
  if (value === null || value === undefined) return '';
  if (resultsNumber.test(value)) return value;
  const inside = value.replace(resultsInner, "$1'$2");
  return resultsFormula.test(value) ? `'${inside}` : inside;
};

// UTF-8 with a mark for Excel, every field quoted, CRLF between rows.
function resultsCsv(names, rows) {
  const quoted = value => '"' + resultsText(value).replaceAll('"', '""') + '"';
  return '\uFEFF' + [names, ...rows].map(row => row.map(quoted).join(',') + '\r\n').join('');
}

// Tab separated. A spreadsheet reads a quoted cell as one, so only a cell that would break the table is quoted.
function resultsTsv(names, rows) {
  const cell = value => {
    const text = resultsText(value);
    return /[\t\r\n]|^"/.test(text) ? '"' + text.replaceAll('"', '""') + '"' : text;
  };
  return [names, ...rows].map(row => row.map(cell).join('\t')).join('\n');
}

// Named by the day of the download; cut is the number of rows when the row limit cut them, else 0.
function resultsFileName(day, cut) {
  const two = n => String(n).padStart(2, '0');
  const date = `${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`;
  return `answer-${date}${cut ? `-first-${cut}-rows` : ''}.csv`;
}

function resultsSave(name, text) {
  const url = URL.createObjectURL(new Blob([text], { type: 'text/csv;charset=utf-8' }));
  el('a', { href: url, download: name }).click();
  // Not at once: the browser may still be reading it.
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}

function resultsButtons(answer) {
  const names = answer.columns.map(c => c.name);
  const shown = answer.rows.length;
  const said = el('span', { role: 'status' });
  const download = button(answer.truncated ? `Download CSV (first ${shown} rows)` : 'Download CSV', 'ghost small', null,
    () => resultsSave(resultsFileName(new Date(), answer.truncated ? shown : 0), resultsCsv(names, answer.rows)));
  let clear;
  const copy = button('Copy table', 'ghost small', 'copy', async () => {
    clearTimeout(clear);
    try {
      await navigator.clipboard.writeText(resultsTsv(names, answer.rows));
      said.textContent = 'Copied';
    } catch {
      said.textContent = 'Copy failed';
    }
    clear = setTimeout(() => { said.textContent = ''; }, 2000);
  });
  return el('span', { className: 'results-tools' }, download, copy, said);
}

// A chart is offered for 2 to 50 rows with one label column and at least one number column; a line when the label is a date.
function resultsChartRule(answer) {
  if (answer.rows.length < 2 || answer.rows.length > 50) return null;
  const isNumber = i => numeric.test(answer.columns[i].type ?? '')
    && answer.rows.every(r => r[i] === null || (r[i].trim() !== '' && Number.isFinite(Number(r[i]))));
  const all = answer.columns.map((_, i) => i);
  const numbers = all.filter(isNumber);
  const labels = all.filter(i => !numbers.includes(i));
  if (labels.length !== 1 || !numbers.length) return null;
  return { label: labels[0], numbers, line: /^(date|timestamp|smalldatetime)/i.test(answer.columns[labels[0]].type) };
}

// From a value to a distance along the axis. Zero is always on it, so that a bar is as long as its value.
function resultsScale(values, length) {
  const known = values.filter(v => v !== null);
  const low = Math.min(0, ...known);
  const span = Math.max(0, ...known) - low || 1;
  return value => known.length ? (value - low) / span * length : 0;
}

function resultsSvg(tag, attributes, ...children) {
  const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.append(...children.filter(Boolean));
  return node;
}

// The width of one character of the chart's text, near enough to keep labels apart.
const resultsChar = 7.5;
const resultsWidest = texts => Math.max(...texts.map(t => t.length)) * resultsChar + 8;

// Text cut to the room it has, with the full text as its title.
function resultsLabel(x, y, anchor, text, room) {
  const fits = Math.max(2, Math.floor(room / resultsChar));
  const cut = text.length > fits;
  return resultsSvg('text', { x, y, 'text-anchor': anchor }, cut ? `${text.slice(0, fits - 1)}…` : text,
    cut && resultsSvg('title', {}, text));
}

// Bars lying flat: label, bar, value on one line each.
function resultsFlat(points, width) {
  const row = 24;
  const labelRoom = Math.min(resultsWidest(points.map(p => p.label)), width * 0.35);
  const valueRoom = Math.min(resultsWidest(points.map(p => p.text)), width * 0.35);
  const scale = resultsScale(points.map(p => p.value), Math.max(40, width - labelRoom - valueRoom));
  const zero = labelRoom + scale(0);
  const shapes = points.flatMap((p, i) => [
    resultsLabel(0, i * row + 16, 'start', p.label, labelRoom - 8),
    p.value !== null && resultsSvg('rect', { x: Math.min(zero, labelRoom + scale(p.value)), y: i * row + 4,
      width: Math.abs(scale(p.value) - scale(0)), height: row - 8 }),
    resultsLabel(width, i * row + 16, 'end', p.text, valueRoom),
  ]);
  return [points.length * row, [...shapes, resultsSvg('line', { x1: zero, x2: zero, y1: 0, y2: points.length * row })]];
}

// Upright bars, where each has room for its value.
function resultsUpright(points, width) {
  const plot = 180, top = 20, height = 260, slot = width / points.length;
  const scale = resultsScale(points.map(p => p.value), plot);
  const y = value => top + plot - scale(value);
  const shapes = points.flatMap((p, i) => {
    const middle = i * slot + slot / 2;
    return [
      p.value !== null && resultsSvg('rect', { x: i * slot + slot * 0.2, y: Math.min(y(0), y(p.value)),
        width: slot * 0.6, height: Math.abs(y(p.value) - y(0)) }),
      resultsLabel(middle, p.value < 0 ? y(p.value) + 16 : y(p.value ?? 0) - 6, 'middle', p.text, slot),
      resultsLabel(middle, height - 6, 'middle', p.label, slot - 8),
    ];
  });
  return [height, [...shapes, resultsSvg('line', { x1: 0, x2: width, y1: y(0), y2: y(0) })]];
}

// A line over dates. A null value leaves a gap. Values and dates are written as often as they fit.
function resultsLine(points, width) {
  const plot = 180, top = 20, height = 260, edge = 6, last = points.length - 1;
  const scale = resultsScale(points.map(p => p.value), plot);
  const y = value => top + plot - scale(value);
  const x = i => edge + i * (width - 2 * edge) / last;
  const path = points.map((p, i) => p.value === null ? ''
    : `${i === 0 || points[i - 1].value === null ? 'M' : 'L'}${x(i)} ${y(p.value)}`).join('');
  const room = resultsWidest(points.flatMap(p => [p.label, p.text]));
  const step = Math.ceil(points.length / Math.max(1, Math.floor(width / (room * 1.5))));
  const shapes = points.flatMap((p, i) => {
    const written = i === last || (i % step === 0 && last - i >= step);
    const anchor = i === 0 ? 'start' : i === last ? 'end' : 'middle';
    return [
      p.value !== null && resultsSvg('circle', { cx: x(i), cy: y(p.value), r: 3 }, resultsSvg('title', {}, `${p.label}: ${p.text}`)),
      written && resultsLabel(x(i), p.value < 0 ? y(p.value) + 18 : y(p.value ?? 0) - 8, anchor, p.text, room),
      written && resultsLabel(x(i), height - 6, anchor, p.label, room),
    ];
  });
  return [height, [resultsSvg('line', { x1: 0, x2: width, y1: y(0), y2: y(0) }), resultsSvg('path', { d: path }), ...shapes]];
}

function resultsPicture(answer, rule, column, width) {
  const points = answer.rows.map(r => ({ label: r[rule.label] ?? 'null',
    value: r[column] === null ? null : Number(r[column]), text: r[column] === null ? 'null' : shorter(r[column]) }));
  if (points.every(p => p.value === null)) return el('p', { className: 'muted' }, 'No numbers to draw.');
  // Dates run from left to right, whichever way the query sorted them.
  if (rule.line) points.sort((a, b) => a.label.localeCompare(b.label));
  const narrow = matchMedia('(max-width: 48rem)').matches;
  const roomEach = Math.max(56, resultsWidest(points.map(p => p.text)));
  const draw = rule.line ? resultsLine : !narrow && points.length * roomEach <= width ? resultsUpright : resultsFlat;
  const [height, shapes] = draw(points, width);
  return resultsSvg('svg', { viewBox: `0 0 ${width} ${height}`, width, height, role: 'img',
    'aria-label': `${answer.columns[column].name} by ${answer.columns[rule.label].name}` }, ...shapes.filter(Boolean));
}

// The "Table" and "Chart" buttons. The table is the default; behind the chart it stays for a screen reader.
function resultsChart(figure, answer, rule) {
  const table = figure.querySelector('.scroll');
  let column = rule.numbers[0];
  let width = 0;
  const title = el('p', { className: 'results-title' });
  const canvas = el('div', { className: 'results-canvas' });
  const draw = () => {
    title.textContent = `${answer.columns[column].name} by ${answer.columns[rule.label].name}`;
    if (width) canvas.replaceChildren(resultsPicture(answer, rule, column, width));
  };
  let chooser = null;
  if (rule.numbers.length > 1) {
    const [label, input] = select('Show', rule.numbers.map(i => [i, answer.columns[i].name]), column);
    input.addEventListener('change', () => { column = Number(input.value); draw(); });
    chooser = label;
  }
  const chart = el('div', { className: 'results-chart', hidden: true }, chooser, title, canvas,
    answer.truncated && el('p', { className: 'muted' }, `The chart shows the first ${answer.rows.length} rows only.`));
  // Also called when the chart is first shown, and when a phone is turned.
  new ResizeObserver(() => {
    const now = canvas.clientWidth;
    if (!now || now === width) return;
    width = now;
    draw();
  }).observe(canvas);
  const show = charted => {
    chart.hidden = !charted;
    table.classList.toggle('results-unseen', charted);
    table.tabIndex = charted ? -1 : 0;
    asTable.ariaPressed = String(!charted);
    asChart.ariaPressed = String(charted);
  };
  const asTable = button('Table', '', null, () => show(false));
  const asChart = button('Chart', '', null, () => show(true));
  show(false);
  figure.prepend(el('div', { className: 'segmented results-views', role: 'group', ariaLabel: 'Show the result as' }, asTable, asChart));
  table.after(chart);
}

function resultTools(figure, answer) {
  if (!answer.rows?.length) return;
  figure.querySelector('figcaption').append(resultsButtons(answer));
  const rule = resultsChartRule(answer);
  if (rule) resultsChart(figure, answer, rule);
}
// End of results.js.
