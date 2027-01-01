// Download, copy and chart: resultTable() in answer.js calls resultTools() with each drawn result, and answerCard()
// places what it leaves on the figure (resultsTabs, resultsKeep). Only the rows already on the screen are used.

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
  const download = button(answer.truncated ? `Download CSV (first ${shown} rows)` : 'Download CSV', 'ghost', null,
    () => resultsSave(resultsFileName(new Date(), answer.truncated ? shown : 0), resultsCsv(names, answer.rows)));
  let clear;
  const copy = button('Copy table', 'ghost', null, async () => {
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

// A size token of the style sheet in pixels.
const resultsToken = name => {
  const root = getComputedStyle(document.documentElement);
  const value = root.getPropertyValue(name).trim();
  return parseFloat(value) * (value.endsWith('rem') ? parseFloat(root.fontSize) : 1);
};

// A bar from the zero line to its value, rounded at the value's end only.
function resultsBar(zero, end, top, height) {
  const way = end < zero ? -1 : 1;
  const round = Math.min(resultsToken('--bar-end'), height / 2, Math.abs(end - zero));
  return resultsSvg('path', { class: 'results-bar', d: `M${zero} ${top}H${end - way * round}`
    + `Q${end} ${top} ${end} ${top + round}V${top + height - round}Q${end} ${top + height} ${end - way * round} ${top + height}H${zero}Z` });
}

// Bars lying flat: label, bar, value on one line each. The sizes are those of the approved sample: a 72 px label
// column, a 40 px value column, 8 px between, rows of 28 px with 4 px between.
function resultsFlat(points, width) {
  const row = 28, step = 32, gap = 8, bar = resultsToken('--bar');
  const labelRoom = Math.min(Math.max(72, resultsWidest(points.map(p => p.label))), width * 0.35) + gap;
  const valueRoom = Math.min(Math.max(40, resultsWidest(points.map(p => p.text))), width * 0.35) + gap;
  const scale = resultsScale(points.map(p => p.value), Math.max(40, width - labelRoom - valueRoom));
  const zero = labelRoom + scale(0);
  const shapes = points.flatMap((p, i) => {
    const middle = i * step + row / 2;
    const value = resultsLabel(width, middle, 'end', p.text, valueRoom);
    value.setAttribute('class', 'results-value');
    return [
      resultsLabel(0, middle, 'start', p.label, labelRoom - gap),
      p.value !== null && resultsBar(zero, labelRoom + scale(p.value), middle - bar / 2, bar),
      value,
    ];
  });
  return [points.length * step - (step - row), shapes];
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
  const draw = rule.line ? resultsLine : resultsFlat;
  const [height, shapes] = draw(points, width);
  return resultsSvg('svg', { class: rule.line ? 'results-over' : 'results-flat', viewBox: `0 0 ${width} ${height}`,
    width, height, role: 'img',
    'aria-label': `${answer.titles?.[column] ?? answer.columns[column].name} by ${answer.titles?.[rule.label] ?? answer.columns[rule.label].name}` }, ...shapes.filter(Boolean));
}

// From here the chart and the table stand side by side (results.css) and there is nothing to switch.
const resultsWide = matchMedia('(min-width: 64rem)');
resultsWide.addEventListener('change', () => {
  for (const table of document.querySelectorAll('.results-charted .scroll')) {
    table.tabIndex = resultsWide.matches || !table.classList.contains('results-unseen') ? 0 : -1;
  }
});
let resultsCharts = 0; // for the ids that join each tab to its view

// The "Chart" and "Table" tabs. The chart is shown first; the table stays for a screen reader behind it.
function resultsChart(figure, answer, rule) {
  const table = figure.querySelector('.scroll');
  let column = rule.numbers[0];
  let width = 0;
  const canvas = el('div', { className: 'results-canvas' });
  const draw = () => {
    if (width) canvas.replaceChildren(resultsPicture(answer, rule, column, width));
  };
  let chooser = null;
  if (rule.numbers.length > 1) {
    const [label, input] = select('Show', rule.numbers.map(i => [i, answer.titles?.[i] ?? answer.columns[i].name]), column);
    input.addEventListener('change', () => { column = Number(input.value); draw(); });
    chooser = label;
  }
  const number = ++resultsCharts;
  const chart = el('div', { className: 'results-chart', id: `results-chart-${number}` }, chooser, canvas,
    answer.truncated && el('p', { className: 'muted small' }, `The chart shows the first ${answer.rows.length} rows only.`));
  chart.setAttribute('role', 'tabpanel');
  table.id = `results-table-${number}`;
  // Also called when the chart is first shown, and when a phone is turned.
  new ResizeObserver(() => {
    const now = canvas.clientWidth;
    if (!now || now === width) return;
    width = now;
    draw();
  }).observe(canvas);
  const tabs = [['Chart', chart.id], ['Table', table.id]].map(([word, controls], i) => {
    const tab = button(word, 'ghost', null, () => show(i === 0));
    tab.setAttribute('role', 'tab');
    tab.setAttribute('aria-controls', controls);
    return tab;
  });
  const show = charted => {
    chart.hidden = !charted;
    table.classList.toggle('results-unseen', charted);
    table.tabIndex = charted && !resultsWide.matches ? -1 : 0;
    tabs.forEach((tab, i) => {
      const on = (i === 0) === charted;
      tab.ariaSelected = String(on);
      tab.tabIndex = on ? 0 : -1;
    });
  };
  const list = el('span', { className: 'results-tabs', ariaLabel: 'Show the result as' }, ...tabs);
  list.setAttribute('role', 'tablist');
  list.addEventListener('keydown', event => {
    if (!['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
    event.preventDefault();
    const other = tabs[tabs[0].tabIndex === 0 ? 1 : 0];
    other.click();
    other.focus();
  });
  show(true);
  figure.classList.add('results-charted');
  figure.resultsTabs = list;
  table.before(chart);
}

function resultTools(figure, answer) {
  if (!answer.rows?.length) return;
  figure.resultsKeep = resultsButtons(answer);
  const rule = resultsChartRule(answer);
  if (rule) resultsChart(figure, answer, rule);
}
// End of results.js.
