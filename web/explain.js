// "What the SQL does": answerCard() calls sqlMeaning() for an answer with SQL; returns [line over the SQL, redraw].
// ---- what the SQL does ----
// Built by rule from the SQL text, never by the model. Every part of the text must be understood: anything else, a
// sub-query, UNION or WITH among it, gives no line at all, because a missing line is better than a wrong one.
// `plain`: a column is said by its short description where it has one, as on the answer card.
function sqlInWords(sql, doc, plain) {
  try {
    return sql.length > longestNamedSql ? '' : sqlRead(sql, doc, false, plain);
  } catch {
    // Whatever cannot be read ends in an error: then there is no line.
    return '';
  }
}

// The column pairs of the joins of a statement that can be read and named fully, for the answer map (answermap.js):
// one [left, right] for each `=` of each ON, an end being { schema, name, column }. Else null. Whether the rest of the
// statement can be put in words does not matter here.
function sqlJoinPairs(sql, doc) {
  try {
    const read = sql.length > longestNamedSql ? null : sqlRead(sql, doc, true);
    return Array.isArray(read) ? read : null;
  } catch {
    return null;
  }
}

function sqlRead(sql, doc, pairsOnly, plain) {
  const unread = () => { throw new Error('not read'); };
  const tokens = sqlNames(sqlTokens(sql));
  // A text that is left open hides what follows it.
  if (tokens.some(t => t.kind === 'string' && !/.['$]$/.test(t.text))) return '';
  let at = 0;

  // ---- reading ----
  const word = (ahead = 0) => {
    const t = tokens[at + ahead];
    if (!t) return '';
    if (t.kind === 'word') return t.word;
    if (t.kind === 'punct') return t.text;
    return t.kind === 'name' && !t.quoted && !t.star && t.parts.length === 1 ? t.parts[0].toLowerCase() : '';
  };
  const eat = (...all) => {
    if (!all.every((w, i) => word(i) === w)) return false;
    at += all.length;
    return true;
  };
  const need = w => { if (!eat(w)) unread(); };
  const take = () => tokens[at++] ?? unread();
  // A keyword or an unquoted word, which stands as a name in the token list.
  const takeWord = () => {
    const w = word() || unread();
    at++;
    return w;
  };
  const listOf = read => {
    const all = [read()];
    while (eat(',')) all.push(read());
    return all;
  };
  const whole = () => {
    const t = take();
    return t.kind === 'number' && /^\d+$/.test(t.text) ? Number(t.text) : unread();
  };

  // A node: `t` is its kind, `kids` are the nodes in it, `op` tells two kinds of the same shape apart.
  const node = (t, kids = [], more = {}) => ({ t, kids, ...more });
  const literal = (text, kind) => node('lit', [], { text, kind });
  const either = (op, read) => () => {
    const all = [read()];
    while (eat(op)) all.push(read());
    return all.length > 1 ? node(op, all) : all[0];
  };
  const negation = () => (eat('not') ? node('not', [negation()]) : predicate());
  const condition = either('or', either('and', negation));

  function predicate() {
    const left = sum();
    if (['=', '<', '>', '!'].includes(word())) {
      let op = take().text;
      if (['=', '>'].includes(word())) op += take().text;
      if (!['=', '<', '>', '<=', '>=', '<>', '!='].includes(op)) unread();
      return node('cmp', [left, sum()], { op });
    }
    if (eat('is')) {
      const not = eat('not');
      if (eat('null')) return node('null', [left], { not });
      if (eat('true') || eat('false')) return node('calc', [left], { op: `is ${not} ${tokens[at - 1].word}` });
      return unread();
    }
    const not = eat('not');
    if (eat('in')) {
      need('(');
      const list = listOf(sum);
      need(')');
      return node('in', [left, ...list], { not });
    }
    if (eat('between')) {
      const low = sum();
      need('and');
      return node('between', [left, low, sum()], { not });
    }
    const anyCase = word() === 'ilike';
    if (eat('like') || eat('ilike')) return node('like', [left, sum()], { not, anyCase });
    return not ? unread() : left;
  }

  const chain = (signs, read) => () => {
    let left = read();
    while (signs.includes(word())) {
      let op = take().text;
      if (op === '|') { need('|'); op = '||'; }
      left = node('calc', [left, read()], { op });
    }
    return left;
  };
  const product = chain(['*', '/', '%'], unary);
  const sum = chain(['+', '-', '|', '&', '^'], product);

  function unary() {
    if (eat('-')) {
      const value = unary();
      return value.kind === 'num' ? literal(`-${value.text}`, 'num') : node('calc', [value], { op: 'minus' });
    }
    if (eat('+') || eat('~')) return node('calc', [unary()], { op: tokens[at - 1].text });
    let value = primary();
    while (eat(':', ':')) value = castTo(value, dataType());
    return value;
  }

  const typeWords = new Set(('tinyint smallint int integer bigint numeric decimal real double precision float varchar nvarchar char nchar'
    + ' text boolean bit date time timestamp timestamptz with zone interval datetime datetime2 smalldatetime datetimeoffset money'
    + ' smallmoney uniqueidentifier uuid').split(' '));
  function dataType() {
    const words = [];
    while (typeWords.has(word())) words.push(takeWord());
    if (!words.length) unread();
    if (eat('(')) {
      listOf(() => (eat('max') ? 0 : whole()));
      need(')');
    }
    // TIMESTAMP(3) WITH TIME ZONE
    while (typeWords.has(word())) words.push(takeWord());
    return words.join(' ');
  }
  // A written value keeps what it says; around anything else the cast only changes how the value is written.
  const castTo = (value, type) => (value.t === 'lit' ? value : node('calc', [value], { op: `cast ${type}`, keeps: true }));

  const aggregates = new Set(['count', 'count_big', 'sum', 'avg', 'min', 'max']);
  const functions = new Set(('round coalesce nullif abs upper lower trim ltrim rtrim length len datediff dateadd datepart date_trunc'
    + ' date_part getdate sysdatetime now floor ceiling ceil isnull concat substring year month day to_char format left right'
    + ' datefromparts eomonth').split(' '));
  // Their first word is a part of a date, not a column.
  const takeDatePart = new Set(['datediff', 'dateadd', 'datepart']);
  const clock = new Set(['current_date', 'current_timestamp', 'localtimestamp']);

  function call(name) {
    need('(');
    if (aggregates.has(name)) {
      const distinct = eat('distinct');
      if (!distinct) eat('all');
      const arg = eat('*') ? null : condition();
      need(')');
      if (['over', 'filter', 'within'].includes(word())) unread();
      return node('agg', arg ? [arg] : [], { op: name === 'count_big' ? 'count' : name, distinct });
    }
    if (!functions.has(name)) unread();
    let part = '';
    if (takeDatePart.has(name)) {
      part = takeWord();
      need(',');
    }
    const args = word() === ')' ? [] : listOf(condition);
    need(')');
    if (['over', 'filter', 'within'].includes(word())) unread();
    // Rounding, and a written value in the place of an empty one, leave an aggregate what it is.
    const keeps = name === 'round' || ((name === 'coalesce' || name === 'isnull') && args.slice(1).every(a => a.t === 'lit'));
    return node('calc', args, { op: `${name} ${part}`, keeps });
  }

  function primary() {
    const t = take();
    if (t.kind === 'number') return literal(t.text, 'num');
    if (t.kind === 'string') return literal(t.text, 'str');
    if (t.text === '(' && t.kind === 'punct') {
      const inside = condition();
      need(')');
      return inside;
    }
    const w = t.kind === 'word' ? t.word : t.kind === 'name' && !t.quoted && t.parts.length === 1 ? t.parts[0].toLowerCase() : '';
    if (w === 'null') return literal('null', 'null');
    if (w === 'true' || w === 'false') return literal(w, 'bool');
    if ((w === 'left' || w === 'right') && word() === '(') return call(w);
    if (w === 'case') {
      const parts = [];
      if (word() !== 'when') parts.push(condition());
      while (eat('when')) {
        parts.push(condition());
        need('then');
        parts.push(condition());
      }
      if (eat('else')) parts.push(condition());
      need('end');
      return node('calc', parts, { op: 'case' });
    }
    if (w === 'cast' && eat('(')) {
      const value = condition();
      need('as');
      const type = dataType();
      need(')');
      return castTo(value, type);
    }
    if (w === 'convert' && eat('(')) {
      const type = dataType();
      need(',');
      const value = condition();
      const style = eat(',') ? whole() : '';
      need(')');
      return node('calc', [value], { op: `convert ${type} ${style}`, keeps: true });
    }
    if (w === 'extract' && eat('(')) {
      const part = takeWord();
      need('from');
      const value = condition();
      need(')');
      return node('calc', [value], { op: `extract ${part}` });
    }
    const typed = tokens[at]?.kind === 'string';
    if (typed && (w === 'date' || w === 'time' || w === 'timestamp')) return literal(take().text, 'str');
    if (typed && w === 'interval') {
      const amount = take().text;
      const unit = ['year', 'month', 'week', 'day', 'hour', 'minute', 'second'].includes(word()) ? takeWord() : '';
      return node('calc', [], { op: `interval ${amount} ${unit}` });
    }
    if (t.kind !== 'name' || t.star) return unread();
    if (word() === '(') {
      // A function of another schema may do anything; `pg_catalog` holds the built-in ones.
      if (t.parts.length > 2 || (t.parts.length === 2 && t.parts[0].toLowerCase() !== 'pg_catalog')) unread();
      return call(t.parts.at(-1).toLowerCase());
    }
    if (clock.has(w)) return node('calc', [], { op: w });
    return node('col', [], { parts: t.parts });
  }

  // ---- the statement ----
  const aliasName = () => {
    const t = tokens[at];
    const named = t && (t.kind === 'quoted' || (t.kind === 'name' && !t.star && t.parts.length === 1));
    if (eat('as')) {
      const next = take();
      if (next.kind === 'string') return next.text.replace(/^[nN]?'|'$/g, '');
      return next.kind === 'name' && next.parts.length === 1 ? next.parts[0] : unread();
    }
    return named ? take().parts[0] : '';
  };
  const known = [...(doc.tables ?? []), ...(doc.views ?? [])];
  const tables = [];
  const table = () => {
    const t = take();
    if (t.kind !== 'name' || t.star || t.parts.length > 2) unread();
    const [name, schema] = [t.parts.at(-1), t.parts.at(-2)];
    const found = known.filter(k => same(k.name, name) && (!schema || (k.schema && same(k.schema, schema))));
    const alias = aliasName();
    // The same table twice cannot be told apart in words.
    if (found.length !== 1 || tables.some(s => s.item === found[0] || same(s.alias || s.item.name, alias || name))) unread();
    tables.push({ item: found[0], alias });
  };

  need('select');
  const distinct = eat('distinct');
  if (!distinct) eat('all');
  let top = null;
  if (eat('top')) {
    const bracket = eat('(');
    top = whole();
    if (bracket) need(')');
    if (word() === 'percent' || word() === 'with') unread();
  }
  const items = listOf(() => {
    if (eat('*')) return { expr: node('star') };
    const t = tokens[at];
    if (t?.kind === 'name' && t.star) {
      at++;
      return { expr: node('star', [], { owner: t.parts }) };
    }
    const expr = condition();
    // `name = value` gives a value a name in SQL Server; it would read as a comparison.
    if (expr.t === 'cmp') unread();
    return { expr, alias: aliasName() };
  });
  need('from');
  table();
  const joins = [];
  for (;;) {
    if (eat('inner')) need('join');
    else if (eat('left') || eat('right') || eat('full')) {
      eat('outer');
      need('join');
    } else if (!eat('join')) break;
    table();
    need('on');
    joins.push(condition());
  }
  const where = eat('where') ? condition() : null;
  const group = eat('group', 'by') ? listOf(sum) : [];
  const having = eat('having') ? condition() : null;
  const order = eat('order', 'by') ? listOf(() => {
    const expr = sum();
    const desc = !eat('asc') && eat('desc');
    const empty = eat('nulls') ? (eat('first') ? 'first' : (need('last'), 'last')) : '';
    return { expr, desc, empty };
  }) : [];
  const limit = eat('limit') ? whole() : null;
  eat(';');
  if (at < tokens.length || (top !== null && limit !== null)) unread();

  // ---- names ----
  const columnIn = (source, name) => (source.item.columns ?? []).filter(c => same(c.name, name));
  const resolve = expr => {
    if (expr.t !== 'col') return expr.kids.forEach(resolve);
    const name = expr.parts.at(-1);
    const owner = expr.parts.slice(0, -1);
    const sources = tables.filter(s => {
      if (!owner.length) return columnIn(s, name).length > 0;
      if (owner.length === 1) return same(s.alias || s.item.name, owner[0]);
      return owner.length === 2 && !s.alias && same(s.item.name, owner[1]) && !!s.item.schema && same(s.item.schema, owner[0]);
    });
    const columns = sources.length === 1 ? columnIn(sources[0], name) : [];
    if (columns.length !== 1) unread();
    expr.source = tables.indexOf(sources[0]);
    expr.name = columns[0].name;
  };
  // A bare name in GROUP BY or ORDER BY may be the new name of an item.
  const named = (expr, columnsFirst) => {
    if (expr.t === 'lit') {
      const item = expr.kind === 'num' && items[Number(expr.text) - 1];
      return item && item.expr.t !== 'star' ? item.expr : unread();
    }
    const bare = expr.t === 'col' && expr.parts.length === 1 && expr.parts[0];
    const item = bare && items.find(i => i.alias && same(i.alias, bare));
    if (item && !(columnsFirst && tables.some(s => columnIn(s, bare).length))) return item.expr;
    resolve(expr);
    return expr;
  };
  items.forEach(i => resolve(i.expr));
  if (where) resolve(where);
  if (having) resolve(having);
  const keys = group.map(expr => named(expr, true));
  const sorts = order.map(o => ({ ...o, expr: named(o.expr, false) }));
  // Each join must only match the new table with an earlier one: anything more would be an unsaid filter.
  joins.forEach((on, i) => {
    resolve(on);
    (on.t === 'and' ? on.kids : [on]).forEach(c => {
      const [a, b] = c.kids;
      if (c.t !== 'cmp' || c.op !== '=' || a.t !== 'col' || b.t !== 'col'
        || Math.max(a.source, b.source) !== i + 1 || a.source === b.source) unread();
    });
  });
  if (pairsOnly) {
    const end = ({ source, name }) => ({ schema: tables[source].item.schema, name: tables[source].item.name, column: name });
    return joins.flatMap(on => (on.t === 'and' ? on.kids : [on]).map(c => c.kids.map(end)));
  }

  // ---- the words ----
  const label = column => {
    const twice = tables.filter(s => columnIn(s, column.name).length).length > 1;
    if (twice) return `${tables[column.source].item.name}.${column.name}`;
    const own = plain ? shortMeaning(columnIn(tables[column.source], column.name)[0]) : '';
    // Inside a sentence a word starts small; a short form such as "GST" stays.
    return own ? own.replace(/^\p{Lu}(?=\p{Ll})/u, first => first.toLowerCase()) : column.name;
  };
  const columnsOf = expr => (expr.t === 'col' ? [expr] : expr.kids.flatMap(columnsOf));
  const andList = (all, last = 'and') => (all.length > 1 ? `${all.slice(0, -1).join(', ')} ${last} ${all.at(-1)}` : all[0]);
  const namesIn = expr => {
    const names = [...new Set(columnsOf(expr).map(label))];
    return names.length ? andList(names) : unread();
  };
  const hasAgg = expr => expr.t === 'agg' || expr.kids.some(hasAgg);
  // The aggregate an item is about, through rounding and casts; nothing when it is more than that.
  const aggOf = expr => (expr.t === 'agg' ? expr : expr.keeps ? aggOf(expr.kids[0]) : null);
  const shape = expr => JSON.stringify(expr.t === 'col' ? [expr.source, expr.name] : [expr.t, expr.op, expr.text, expr.distinct, expr.kids.map(shape)]);
  const isRows = agg => agg.op === 'count' && (!agg.kids.length || (agg.kids[0].t === 'lit' && agg.kids[0].kind !== 'null'));
  const argument = agg => (agg.kids[0].t === 'col' ? label(agg.kids[0]) : `a calculation on ${namesIn(agg.kids[0])}`);

  const [first, ...others] = tables.map(s => s.item.name);
  const from = others.length ? `${first} joined with ${andList(others)}` : first;

  const aggregated = keys.length > 0 || [...items, ...sorts].some(x => hasAgg(x.expr)) || !!having;
  let main;
  if (aggregated) {
    if (distinct) unread();
    const grouped = new Set(keys.map(shape));
    const groupedColumns = new Set(keys.filter(k => k.t === 'col').map(shape));
    // What is not an aggregate must be one value for each group.
    const perGroup = expr => grouped.has(shape(expr)) || (expr.kids.length > 0 && expr.kids.every(k => k.t === 'lit' || perGroup(k)))
      || (expr.t === 'col' && groupedColumns.has(shape(expr)));
    const phrases = [];
    items.forEach(({ expr }) => {
      if (expr.t === 'star') unread();
      if (!hasAgg(expr)) {
        if (expr.t !== 'lit' && !perGroup(expr)) unread();
        return;
      }
      const agg = aggOf(expr) ?? unread();
      if (agg.kids.some(hasAgg) || (!agg.kids.length && agg.op !== 'count')) unread();
      const different = agg.distinct ? 'the different values of ' : '';
      if (isRows(agg) && !agg.distinct) phrases.push('counts rows');
      else if (agg.op === 'count') phrases.push(`counts ${agg.distinct ? different : 'the values of '}${argument(agg)}`);
      else {
        const verb = { sum: 'adds up', avg: 'averages', min: 'finds the smallest', max: 'finds the largest' }[agg.op];
        phrases.push(`${verb} ${agg.op === 'sum' || agg.op === 'avg' ? different : ''}${argument(agg)}`);
      }
    });
    if (!phrases.length) unread();
    const verbs = andList([...new Set(phrases)]);
    main = verbs === 'counts rows' ? `counts rows of ${from}` : `${verbs} from ${from}`;
  } else {
    const parts = items.map(({ expr }) => {
      if (expr.t === 'col') return label(expr);
      if (expr.t !== 'star') return `a calculation on ${namesIn(expr)}`;
      if (!expr.owner) return 'all columns';
      const owners = tables.filter(s => same(s.alias || s.item.name, expr.owner.at(-1)));
      return owners.length === 1 ? `all columns of ${owners[0].item.name}` : unread();
    });
    const listed = parts.length > 4 ? `${parts.length} columns` : andList(parts);
    if (distinct) {
      const what = items[0].expr.t === 'star' ? 'rows' : `${parts.length > 1 ? 'combinations' : 'values'} of ${listed}`;
      main = `lists the different ${what} from ${from}`;
    } else {
      main = `lists ${listed}${listed === 'all columns' ? ' of' : ' from'} ${from}`;
    }
  }

  const said = [main];
  if (keys.length) {
    said[0] += ` for each ${andList(keys.map(k => (k.t === 'col' ? label(k) : `result of a calculation on ${namesIn(k)}`)))}`;
  }

  // A written value as it is shown; nothing for one that would not read well.
  const shown = expr => {
    if (expr.t !== 'lit' || expr.kind === 'null') return '';
    if (expr.kind !== 'str') return expr.text;
    const text = expr.text.replace(/^[nN](?=')/, '');
    return text.startsWith("'") && text.length <= 40 && !/[\\\n\r]/.test(text) ? text : '';
  };
  const turned = { '<': '>', '>': '<', '<=': '>=', '>=': '<=' };
  const compared = (op, date) => ({
    '=': 'is', '<>': 'is not', '!=': 'is not',
    '<': date ? 'is before' : 'is less than', '>': date ? 'is after' : 'is more than',
    '<=': date ? 'is on or before' : 'is at most', '>=': date ? 'is on or after' : 'is at least',
  })[op];
  const isDate = text => /^'\d{4}-\d{2}-\d{2}/.test(text);
  // One condition in words, or nothing when it can only be named.
  const plainly = c => {
    let [left, right] = c.kids;
    let { op } = c;
    if (c.t === 'cmp') {
      if (left.t === 'lit') [left, right, op] = [right, left, turned[op] ?? op];
      const value = shown(right);
      return left.t === 'col' && value ? `${label(left)} ${compared(op, isDate(value))} ${value}` : '';
    }
    if (!left || left.t !== 'col') return '';
    const name = label(left);
    if (c.t === 'null') return `${name} ${c.not ? 'has a value' : 'has no value'}`;
    const values = c.kids.slice(1).map(shown);
    if (!values.every(Boolean)) return '';
    if (c.t === 'between') return `${name} ${c.not ? 'is not' : 'is'} from ${values[0]} to ${values[1]}`;
    if (c.t === 'like') return `${name} ${c.not ? 'does not match' : 'matches'} the pattern ${values[0]}${c.anyCase ? ' (capital letters do not matter)' : ''}`;
    if (c.t !== 'in' || values.length > 6) return '';
    if (values.length === 1) return `${name} ${c.not ? 'is not' : 'is'} ${values[0]}`;
    if (!c.not) return `${name} is one of ${andList(values, 'or')}`;
    return values.length === 2 ? `${name} is neither ${values[0]} nor ${values[1]}` : `${name} is not any of ${andList(values, 'or')}`;
  };

  if (where) {
    if (hasAgg(where)) unread();
    const all = where.t === 'and' ? where.kids.flatMap(k => (k.t === 'and' ? k.kids : [k])) : [where];
    const phrases = [...new Set(all.map(c => plainly(c) || `a condition on ${namesIn(c)} holds`))];
    said.push(phrases.length > 4 ? `only rows that pass conditions on ${namesIn(where)}` : `only rows where ${andList(phrases)}`);
  }

  // What an aggregate is called once it has been worked out.
  const total = agg => {
    const column = agg.kids[0]?.t === 'col' ? label(agg.kids[0]) : '';
    if (agg.op === 'count') {
      if (isRows(agg) && !agg.distinct) return 'the count';
      return `the number of ${agg.distinct ? 'different ' : ''}values${column ? ` of ${column}` : ''}`;
    }
    const noun = { sum: 'the total', avg: 'the average', min: 'the smallest value', max: 'the largest value' }[agg.op];
    return column ? `${noun} of ${column}` : noun;
  };
  if (having) {
    if (!keys.length || !hasAgg(having)) unread();
    const agg = having.t === 'cmp' && aggOf(having.kids[0]);
    const value = agg ? shown(having.kids[1]) : '';
    const what = agg && isRows(agg) && !agg.distinct ? 'the number of rows' : agg && total(agg);
    said.push(value ? `only groups where ${what} ${compared(having.op)} ${value}` : 'only groups that pass a further condition');
  }

  if (sorts.length) {
    said.push(`sorted by ${sorts.map(({ expr, desc, empty }) => {
      const agg = aggOf(expr);
      if (!agg && hasAgg(expr)) unread();
      const key = agg ? total(agg) : expr.t === 'col' ? label(expr) : `a calculation on ${namesIn(expr)}`;
      return `${key}${desc ? ', highest first' : ''}${empty ? ` (empty values ${empty})` : ''}`;
    }).join(', then ')}`);
  }

  const most = top ?? limit;
  if (most !== null) {
    const rows = most === 1 ? 'row' : 'rows';
    said.push(sorts.length ? `first ${most === 1 ? '' : `${most} `}${rows}` : `no more than ${most} ${rows}`);
  }
  return said.join(', ');
}
// ---- end of what the SQL does ----

function sqlMeaning({ answer, sql, known }) {
  if (['blocked', 'failed', 'cannot_answer'].includes(answer.status)) return;
  const line = el('p', { className: 'sql-meaning' });
  const draw = () => {
    const text = sqlInWords(sql(), known.doc);
    line.hidden = !text;
    // The heading over this line says what it is (answer.js).
    line.textContent = text ? `${text[0].toUpperCase()}${text.slice(1)}.` : '';
  };
  draw();
  return [line, draw];
}
