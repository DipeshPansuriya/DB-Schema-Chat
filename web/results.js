// Download, copy and chart: resultTable() in answer.js calls resultTools() with each drawn result.
// Only the rows already on the screen are used.

// A spreadsheet reads a cell that starts like this as a formula, also after spaces. A plain number stays a number.
const resultsFormula = /^\s*[=+\-@＝＋－＠]|^ *[\t\r]/;
const resultsNumber = /^-?\d+(\.\d+)?([eE][+-]?\d+)?$/;
const resultsText = value => {
  if (value === null || value === undefined) return '';
  return resultsFormula.test(value) && !resultsNumber.test(value) ? `'${value}` : value;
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

function resultTools(figure, answer) {
  if (!answer.rows?.length) return;
  figure.querySelector('figcaption').append(resultsButtons(answer));
}
// End of results.js.
