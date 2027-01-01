// ---- example answer ----
// A marked example in the sample workspace (docs/NEW-LOOK.md, section 4): made-up rows written here. It asks the server
// nothing, stores nothing and has no Run and no thumbs. A demo has no sample workspace, so it has no example.
const EXAMPLE_ROWS = [['Pune', 62], ['Mumbai', 48], ['Surat', 37], ['Jaipur', 31], ['Delhi', 22]];
const EXAMPLE_SQL = 'SELECT c_city, count(*) AS customers\nFROM public.cust_mst\nGROUP BY c_city\nORDER BY customers DESC';

function exampleButton(workspace, open) {
  const sample = !hosted && !workspace.hasConnection && /^Sample shop \(no database\)( \d+)?$/.test(workspace.name);
  return sample ? button('See an example answer', 'small', 'chart', open) : null;
}

// The same shape as answerCard(): { turn, details }.
function exampleAnswer() {
  const most = Math.max(...EXAMPLE_ROWS.map(([, count]) => count));
  const chart = el('ul', { className: 'example-chart', ariaLabel: 'Customers in each city' }, ...EXAMPLE_ROWS.map(([city, count]) =>
    el('li', {}, el('span', {}, city),
      resultsSvg('svg', { width: '100%', height: '100%', 'aria-hidden': 'true' }, resultsSvg('rect', { width: `${(100 * count) / most}%`, height: '100%' })),
      el('b', {}, String(count)))));
  const table = el('div', { className: 'scroll', tabIndex: 0, role: 'region', ariaLabel: 'Example table' }, el('table', {},
    el('thead', {}, el('tr', {}, el('th', {}, 'City'), el('th', { className: 'num' }, 'Customers'))),
    el('tbody', {}, ...EXAMPLE_ROWS.map(([city, count]) => el('tr', {}, el('td', {}, city), el('td', { className: 'num' }, String(count)))))));
  const result = el('div', { className: 'example-result' }, chart, table);
  const views = ['Chart', 'Table'].map(word => button(word, 'ghost small', null, () => view(word)));
  const view = word => {
    result.dataset.view = word;
    for (const node of views) node.setAttribute('aria-pressed', String(node.textContent === word));
  };
  view('Chart');
  const open = button('Details and SQL', 'ghost small', null);
  open.dataset.open = 'details';
  open.setAttribute('aria-haspopup', 'dialog');
  // The mark and the bubble of a real answer (answer.js).
  const [reply] = answerShell('example', [badge('Example, not from your data', 'warn'), result,
    el('p', { className: 'said' }, 'Counted the customers in each city, from a made-up customers table.'),
    el('div', { className: 'links' }, el('span', { role: 'group', ariaLabel: 'Show the result as' }, ...views), open)]);
  const turn = el('article', { className: 'example' }, youBubble('How many customers are there in each city?'), reply);
  const details = el('div', { className: 'answer-details' },
    el('section', {}, el('p', { className: 'muted small' }, 'Example, not from your data. The rows are made up, and nothing was run.')),
    el('section', {}, el('h3', {}, 'What this answer used'), el('p', {}, 'Counts the rows of cust_mst for each c_city, largest first.')),
    el('section', { className: 'sql' }, el('details', { className: 'showsql' }, el('summary', {}, 'Show SQL'), el('pre', {}, highlight(EXAMPLE_SQL)))));
  return { turn, details };
}
