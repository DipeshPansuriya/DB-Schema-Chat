// Starter questions in an empty chat: ask() in chat.js calls starters() after each draw of the chips; pick(text) fills the question box.
const STARTER_MOST = 6;
const STARTER_SAVED = 3;
const STARTER_DATE = /^(date|timestamp|datetime|smalldatetime)/i;
// The shapes of the made questions. A shape with `column` is offered only for a table that has such a column in use.
const STARTER_SHAPES = [
  { make: table => `How many rows are in ${table}?` },
  { column: c => Object.keys(c.values ?? {}).length > 0, make: (table, column) => `How many rows of ${table} are there for each ${column}?` },
  { column: c => STARTER_DATE.test(c.type ?? ''), make: (table, column) => `Show the 10 newest rows of ${table} by ${column}` },
];

// Made from the stored knowledge, with no model call. The shapes take turns, and a table is used again by a shape only
// when no table it has not used is left for it.
function starterMade(doc) {
  const tables = doc.tables.filter(t => !t.excluded);
  const name = t => (tables.filter(other => other.name === t.name).length > 1 ? `${t.schema}.${t.name}` : t.name);
  const found = STARTER_SHAPES.map(shape => {
    const questions = [];
    for (const t of tables) {
      const column = shape.column && (t.columns ?? []).find(c => !c.excluded && shape.column(c));
      if (shape.column && !column) continue;
      questions.push({ table: t, text: shape.make(name(t), column?.name) });
    }
    return questions;
  });
  const made = [];
  const used = new Map();
  const uses = q => used.get(q.table) ?? 0;
  while (found.some(list => list.length)) {
    for (const list of found) {
      if (!list.length) continue;
      const least = Math.min(...list.map(uses));
      const [next] = list.splice(list.findIndex(q => uses(q) === least), 1);
      used.set(next.table, least + 1);
      made.push(next.text);
    }
  }
  return made;
}

// One row of whole chips, as on the sample: those that do not fit wait behind "More", which opens them under each other
// or in further rows. The row is measured again when its width changes.
function starterRow(box) {
  const chips = [...box.querySelectorAll('button')];
  if (!chips.length) return;
  const more = button('More', 'chip more-chip', null, () => {
    box.classList.toggle('open');
    fit();
  });
  const fit = () => {
    const open = box.classList.contains('open');
    more.textContent = open ? 'Fewer' : 'More';
    more.setAttribute('aria-expanded', String(open));
    for (const chip of chips) chip.hidden = false;
    chips[0].classList.remove('shrink');
    more.hidden = false;
    if (open || !box.clientWidth) return;
    // A phone shows two at most (chat.css), so "More" is needed for a third even when the row has room.
    const over = () => box.scrollWidth > box.clientWidth;
    // Words that do not fit whole in their chip: cut with dots, or past the two lines of a phone.
    const cut = chip => {
      const text = chip.querySelector('span');
      return text.scrollHeight > text.clientHeight || text.scrollWidth > text.clientWidth;
    };
    const tooMuch = () => over() || chips.some(chip => !chip.hidden && cut(chip));
    const narrow = matchMedia('(max-width: 40rem)').matches;
    // Three at most, two on a phone: this row stands over a conversation.
    chips.slice(narrow ? 2 : 3).forEach(chip => { chip.hidden = true; });
    more.hidden = !chips.some(chip => chip.hidden);
    if (!tooMuch() && more.hidden) return;
    more.hidden = false;
    for (let last = chips.length - 1; last > 0 && tooMuch(); last--) chips[last].hidden = true;
    // A single question longer than the row wraps inside its chip.
    if (cut(chips[0]) || over()) chips[0].classList.add('shrink');
  };
  // A question was picked: the row closes again.
  for (const chip of chips) {
    chip.addEventListener('click', () => {
      box.classList.remove('open');
      fit();
    });
  }
  box.append(more);
  box.fitStarters = fit;
  if (!box.starterSize) {
    let width;
    box.starterSize = new ResizeObserver(() => requestAnimationFrame(() => {
      if (box.clientWidth === width) return;
      width = box.clientWidth;
      box.fitStarters();
    }));
    box.starterSize.observe(box);
  }
  fit();
}

// The tables a question is about, said under it on its tile.
function starterReads(doc, question, sql) {
  const tables = doc.tables.filter(t => !t.excluded);
  const words = question.split(/[\s?,]+/);
  const found = sql && sql.length <= longestNamedSql ? namedInSql(sql, doc).tables.map(t => t.item)
    : tables.filter(t => words.includes(t.name) || words.includes(`${t.schema}.${t.name}`));
  const names = found.map(t => t.name).join(', ');
  const meaning = found.length === 1 ? found[0].meaning : '';
  return [names && `Reads ${names}`, meaning].filter(Boolean).join(': ');
}

// A large starter question of a new chat.
function starterTile(text, mark, reads, pick) {
  const about = [mark === 'check' ? 'Checked answer' : '', reads].filter(Boolean).join(' · ');
  const node = el('button', { type: 'button', className: 'starter-tile', title: about ? `${text} (${about})` : text }, icon(mark ?? 'chat'),
    el('span', {}, el('span', { className: 'starter-question' }, text), about ? el('small', {}, about) : ''));
  node.addEventListener('click', () => pick(text));
  return node;
}

// Saved questions that still work come first, under their own heading; made ones fill up to STARTER_MOST.
// `box` is the row above the question box, `tiles` the large ones of a new chat.
function starters({ box, tiles, heading, saved, doc, pick }) {
  const mine = saved.filter(q => !q.problem).slice(0, STARTER_SAVED).map(q => q.question);
  const made = starterMade(doc).filter(text => !mine.includes(text)).slice(0, STARTER_MOST - mine.length);
  // The row above the question box has no room for headings: a checked one says so by its mark and its title.
  const chip = (text, mark) => Object.assign(button(text, 'chip', mark, () => pick(text)), { title: mark ? `Checked question: ${text}` : text });
  heading.textContent = mine.length ? 'Checked questions' : 'Try these';
  heading.hidden = !mine.length && !made.length;
  box.replaceChildren(...mine.map(text => chip(text, 'check')),
    ...(mine.length && made.length ? [el('h3', { className: 'try-heading sr' }, 'Try these')] : []),
    ...made.map(text => chip(text)));
  starterRow(box);
  const sqlOf = text => saved.find(q => q.question === text)?.sql;
  const large = [...mine.map(text => [text, 'check']), ...made.map(text => [text])];
  tiles.replaceChildren(...(large.length ? [el('h3', {}, 'Try these'), el('div', { className: 'starter-grid' },
    ...large.map(([text, mark]) => starterTile(text, mark, starterReads(doc, text, sqlOf(text)), pick)))] : []));
}
