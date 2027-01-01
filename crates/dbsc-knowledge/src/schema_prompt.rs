//! Chooses the tables and views for one question and writes them in the compact form (AI-PROMPTS.md 1).

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

use dbsc_core::{ColumnInfo, GlossaryTerm, JoinInfo, KnowledgeModel, SendTables, TableInfo, ViewInfo};

/// `<schema>`, `<description>` and `<glossary>` together (PLAN.md 11.3, step 2).
pub const BUDGET: usize = 9_000;
/// Up to this size a model set to `SendTables::Whole` is sent the whole schema.
pub const WHOLE: usize = 18_000;
/// The best scored tables that are sent, before the tables that join them.
pub const MAX_PICKED: usize = 4;
/// Up to this size (or the budget, if smaller) the room left is filled with more tables.
pub const FILL: usize = 8_000;
/// Of the tables a written rule names, sent beside the picked ones.
pub const RULE_TABLES: usize = 3;
/// The best scored views that are sent. `MAX_PICKED` counts tables only.
pub const MAX_VIEWS: usize = 3;
/// Of a path that connects two picked tables.
const MAX_JOINS: usize = 3;
/// A longer description or glossary is cut to the lines and terms of the question.
const WHOLE_DESCRIPTION: usize = 2000;
const WHOLE_GLOSSARY: usize = 1000;
/// Of the list of tables and columns a repair is given.
const REPAIR_CHARS: usize = 1500;

const NOISE: [&str; 15] =
    ["the", "and", "for", "all", "with", "show", "how", "many", "are", "was", "per", "last", "each", "from", "total"];

/// "Share data values with the AI" is off (ADR 0004, N2): no value of a column, stored or uploaded, is left to be
/// written into a prompt. Call it before `select`, which measures what `build` writes.
pub fn leave_out_values(doc: &mut KnowledgeModel) {
    doc.tables.iter_mut().flat_map(|table| &mut table.columns).for_each(|column| column.values = Default::default());
}

/// "schema.table"
pub fn table_name(table: &TableInfo) -> String {
    format!("{}.{}", table.schema, table.name)
}

/// The reference's ordinal order: by UTF-16 unit.
fn ordinal(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The reference counted sizes in UTF-16 units.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

pub(crate) fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .map(|w| if w.len() > 3 { w.strip_suffix('s').unwrap_or(w) } else { w })
        .filter(|w| w.len() > 2 && !NOISE.contains(w))
        .map(str::to_string)
        .collect()
}

/// What the model is told for one question.
pub enum Choice<'a> {
    Send(Sent<'a>),
    /// No table matches a word: ask what it is about, with these to choose from. No model call.
    Ask(Vec<String>),
}

pub struct Sent<'a> {
    pub tables: Vec<&'a TableInfo>,
    /// By name.
    pub views: Vec<&'a ViewInfo>,
    /// `<schema>`, `<description>` and `<glossary>`.
    pub knowledge: String,
}

/// The views of `views` (the usable ones, `views::usable`) that share a word with `questions` (the earlier ones of the
/// conversation and this one) are chosen, at most `MAX_VIEWS`, and go beside the tables, never in place of them: a
/// schema that fits in `budget` with them is sent whole. A larger one is narrowed: the best `MAX_PICKED` tables and the joins between them, then their parents and
/// code tables while the budget lasts, then, up to `FILL`, other tables that share a word and the neighbours of those
/// sent. Before the parents come the tables a written rule names (`named_by_rules`). A view counts in these sizes and is
/// never left out for them. `asked_before`: the conversation was asked back already. `send`, the model's value: `Strict`
/// adds no rule-named table and fills nothing; `Whole` also sends a schema of up to `WHOLE` whole.
pub fn select<'a>(
    doc: &'a KnowledgeModel,
    views: &[&'a ViewInfo],
    questions: &[&str],
    asked_before: bool,
    budget: usize,
    send: SendTables,
) -> Choice<'a> {
    choose(doc, views, questions, asked_before, budget, send, None)
}

/// As `select`, for the tables a person picked (`table_name`, not excluded): they are the picked ones, whatever their
/// words, also in a schema that would fit whole. With them go the joins between them, their parents and code tables.
/// No other table is added and nothing is asked back.
pub fn select_picked<'a>(
    doc: &'a KnowledgeModel,
    views: &[&'a ViewInfo],
    questions: &[&str],
    names: &[String],
    budget: usize,
    send: SendTables,
) -> Choice<'a> {
    choose(doc, views, questions, false, budget, send, Some(names))
}

fn choose<'a>(
    doc: &'a KnowledgeModel,
    views: &[&'a ViewInfo],
    questions: &[&str],
    asked_before: bool,
    budget: usize,
    send: SendTables,
    names: Option<&[String]>,
) -> Choice<'a> {
    let mut tables: Vec<&TableInfo> = doc.tables.iter().filter(|t| !t.excluded).collect();
    tables.sort_by(|a, b| ordinal(&table_name(a), &table_name(b)));

    let said: HashSet<String> = questions.iter().flat_map(|q| words(q)).collect();
    let mut asked = said.clone();
    let meanings = doc.glossary.iter().filter(|g| words(&g.term).iter().any(|w| said.contains(w)));
    asked.extend(meanings.flat_map(|g| words(&g.meaning)));

    let views = best_views(views, &asked);
    let view_blocks = |meanings| views.iter().map(|v| render_view(v, meanings)).collect::<Vec<_>>();
    let mut before = view_blocks(true);
    let whole = assemble(&[before.clone(), table_blocks(doc, &tables)].concat(), &doc.description, &all_terms(doc));
    let limit = if send == SendTables::Whole { budget.max(WHOLE) } else { budget };
    if names.is_none() && (length(&whole) <= limit || tables.is_empty()) {
        return Choice::Send(Sent { tables, views, knowledge: whole });
    }

    let scores: Vec<usize> = tables.iter().map(|t| score(t, &asked)).collect();
    let links = links(doc, &tables);
    // best first, then by name
    let by_score = |wanted: &mut Vec<usize>| wanted.sort_by_key(|i| (Reverse(scores[*i]), *i));

    let mut picked: Vec<usize> = match names {
        Some(names) => (0..tables.len()).filter(|i| names.contains(&table_name(tables[*i]))).collect(),
        None => (0..tables.len()).filter(|i| scores[*i] > 0).collect(),
    };
    by_score(&mut picked);
    picked.truncate(MAX_PICKED);
    if picked.is_empty() && names.is_none() {
        let mut most: Vec<usize> = (0..tables.len()).collect();
        most.sort_by_key(|i| Reverse(links.iter().filter(|(a, b)| a == i || b == i).count()));
        most.truncate(MAX_PICKED);
        if !asked_before {
            let about = |t: &TableInfo| if t.meaning.is_empty() { clean_name(&t.name) } else { clean(&t.meaning) };
            return Choice::Ask(most.into_iter().map(|i| about(tables[i])).collect());
        }
        picked = most;
    }

    let mut sent = picked.clone();
    for on_the_way in paths(&links, &picked, tables.len()) {
        if !sent.contains(&on_the_way) {
            sent.push(on_the_way);
        }
    }

    let (description, terms) = described(doc, &said, &asked);

    let mut blocks: Vec<String> = sent.iter().map(|i| render(doc, tables[*i], None)).collect();
    let size = |before: &[String], blocks: &[String]| {
        length(&assemble(before, &description, &terms)) + blocks.iter().map(|b| length(b)).sum::<usize>()
    };
    if size(&before, &blocks) > budget {
        // Views, picked and path tables are never dropped: first the column meanings of the views are left out, then the
        // meanings and then the value lists of table columns nobody asked about.
        before = view_blocks(false);
        for values in [false, true] {
            if size(&before, &blocks) <= budget {
                break;
            }
            blocks = sent.iter().map(|i| render(doc, tables[*i], Some(Trim { asked: &asked, values }))).collect();
        }
    } else {
        let mut used = size(&before, &blocks);
        // a block that would pass the limit is skipped, so a smaller one after it may still go
        let mut add = |i: usize, limit: usize, sent: &mut Vec<usize>| {
            let block = render(doc, tables[i], None);
            if !sent.contains(&i) && used + length(&block) <= limit {
                used += length(&block);
                sent.push(i);
                blocks.push(block);
            }
        };
        let more = send != SendTables::Strict && names.is_none();
        // what a written rule needs beside them
        let ruled = if more { named_by_rules(doc, &tables, &sent, &asked, &scores) } else { Vec::new() };
        ruled.into_iter().for_each(|i| add(i, budget, &mut sent));
        let mut parents: Vec<usize> = joins_in_use(doc)
            .filter(|j| j.kind == "many-to-one" && !hidden(doc, &j.from) && !hidden(doc, &j.to))
            .filter(|j| picked.iter().any(|i| table_name(tables[*i]) == table_of(&j.from)))
            .filter_map(|j| tables.iter().position(|t| table_name(t) == table_of(&j.to)))
            .collect();
        by_score(&mut parents);
        parents.into_iter().for_each(|i| add(i, budget, &mut sent));
        if sent.iter().any(|i| has_unjoined_code(doc, tables[*i])) {
            (0..tables.len()).filter(|i| is_code_table(doc, tables[*i])).for_each(|i| add(i, budget, &mut sent));
        }
        // The room left: first the other tables that share a word, then the neighbours of what is sent by then.
        if more {
            let fill = FILL.min(budget);
            let mut scoring: Vec<usize> = (0..tables.len()).filter(|i| scores[*i] > 0).collect();
            by_score(&mut scoring);
            scoring.into_iter().for_each(|i| add(i, fill, &mut sent));
            neighbours(&links, &sent).into_iter().for_each(|i| add(i, fill, &mut sent));
        }
    }

    blocks.sort_by(|a, b| ordinal(heading(a), heading(b)));
    let knowledge = assemble(&[before, blocks].concat(), &description, &terms);
    Choice::Send(Sent { tables: sent.into_iter().map(|i| tables[i]).collect(), views, knowledge })
}

/// The description and the glossary, a long one cut to the lines and terms of the question.
fn described<'a>(doc: &'a KnowledgeModel, said: &HashSet<String>, asked: &HashSet<String>) -> (String, Vec<&'a GlossaryTerm>) {
    let description = if length(&doc.description) <= WHOLE_DESCRIPTION {
        doc.description.clone()
    } else {
        let about = |line: &&str| words(line).iter().any(|w| asked.contains(w));
        doc.description.lines().filter(about).collect::<Vec<_>>().join("\n")
    };
    let mut terms = all_terms(doc);
    if terms.iter().map(|g| length(&term_line(g)) + 1).sum::<usize>() > WHOLE_GLOSSARY {
        terms.retain(|g| words(&g.term).iter().any(|w| said.contains(w)));
    }
    (description, terms)
}

/// The words of a name, of what is said about it, and of its columns. Notes of a view are not among them: "cancelled
/// orders are left out" must not match a question about cancelled orders.
type Words = [HashSet<String>; 3];

/// 3 for a word of the name, 2 of what is said, 1 of a column; each word of the question counts once, at its highest.
fn weigh([name, about, columns]: &Words, asked: &HashSet<String>) -> usize {
    asked
        .iter()
        .map(|w| {
            if name.contains(w) {
                3
            } else if about.contains(w) {
                2
            } else {
                usize::from(columns.contains(w))
            }
        })
        .sum()
}

fn set(text: &str) -> HashSet<String> {
    words(text).into_iter().collect()
}

fn view_words(view: &ViewInfo) -> Words {
    let columns = view.columns.iter().flat_map(|c| words(&format!("{} {}", c.name, c.meaning))).collect();
    [set(&view.name), set(&view.meaning), columns]
}

/// The `MAX_VIEWS` best scored views with a score, then by name.
fn best_views<'a>(views: &[&'a ViewInfo], asked: &HashSet<String>) -> Vec<&'a ViewInfo> {
    let mut scored: Vec<(usize, &ViewInfo)> =
        views.iter().map(|v| (weigh(&view_words(v), asked), *v)).filter(|(score, _)| *score > 0).collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| ordinal(&a.1.name, &b.1.name)));
    let mut best: Vec<&ViewInfo> = scored.into_iter().take(MAX_VIEWS).map(|(_, view)| view).collect();
    best.sort_by(|a, b| ordinal(&a.name, &b.name));
    best
}

/// The words of the table's name, of its meaning and usage, and of its columns' names, meanings and value labels.
fn table_words(table: &TableInfo) -> Words {
    let columns = table.columns.iter().filter(|c| !c.excluded).flat_map(column_words).collect();
    [set(&table.name), set(&format!("{} {}", table.meaning, table.usage)), columns]
}

fn score(table: &TableInfo, asked: &HashSet<String>) -> usize {
    weigh(&table_words(table), asked)
}

fn column_words(column: &ColumnInfo) -> Vec<String> {
    let labels: Vec<&str> = column.values.iter().map(|(_, label)| label).collect();
    words(&format!("{} {} {}", column.name, column.meaning, labels.join(" ")))
}

/// The joins of the document but those a person marked wrong, which count nowhere.
fn joins_in_use(doc: &KnowledgeModel) -> impl Iterator<Item = &JoinInfo> {
    doc.joins.iter().filter(|join| !join.excluded)
}

/// The joins a path may use, confirmed or guessed, as pairs of indexes into `tables`.
fn links(doc: &KnowledgeModel, tables: &[&TableInfo]) -> Vec<(usize, usize)> {
    let names: Vec<String> = tables.iter().map(|t| table_name(t)).collect();
    let at = |column_id: &str| names.iter().position(|n| n == table_of(column_id));
    joins_in_use(doc)
        .filter(|j| !hidden(doc, &j.from) && !hidden(doc, &j.to))
        .filter_map(|j| Some((at(&j.from)?, at(&j.to)?)))
        .collect()
}

/// The tables on the shortest path, of at most `MAX_JOINS` joins, from the best picked table to each other one.
fn paths(links: &[(usize, usize)], picked: &[usize], tables: usize) -> Vec<usize> {
    let Some((&best, others)) = picked.split_first() else { return Vec::new() };
    let mut near = vec![BTreeSet::new(); tables];
    for &(a, b) in links {
        near[a].insert(b);
        near[b].insert(a);
    }
    // for each table reached: the one before it, and the number of joins
    let mut reached: Vec<Option<(usize, usize)>> = vec![None; tables];
    reached[best] = Some((best, 0));
    let mut queue = VecDeque::from([(best, 0)]);
    while let Some((from, joins)) = queue.pop_front() {
        if joins == MAX_JOINS {
            continue;
        }
        for &to in &near[from] {
            if reached[to].is_none() {
                reached[to] = Some((from, joins + 1));
                queue.push_back((to, joins + 1));
            }
        }
    }
    let mut between = Vec::new();
    for &other in others {
        let mut step = reached[other];
        while let Some((before, _)) = step.filter(|(before, _)| *before != best) {
            between.push(before);
            step = reached[before];
        }
    }
    between
}

/// The tables not in `sent` that a written rule names, at most `RULE_TABLES`. A rule is a part of the description or
/// a glossary entry; it applies when it shares two words with the question and the names and meanings of `sent`.
/// Named by two words next to each other comes first, then the rule sharing more words, then the score, then the name.
fn named_by_rules(
    doc: &KnowledgeModel,
    tables: &[&TableInfo],
    sent: &[usize],
    asked: &HashSet<String>,
    scores: &[usize],
) -> Vec<usize> {
    let mut known = asked.clone();
    for &i in sent {
        known.extend(words(&tables[i].name));
        known.extend(words(&tables[i].meaning));
    }
    let applying: Vec<(usize, Vec<String>)> = rule_units(doc)
        .into_iter()
        .map(|unit| (unit.iter().filter(|w| known.contains(*w)).collect::<HashSet<_>>().len(), unit))
        .filter(|(shared, _)| *shared >= 2)
        .collect();
    let mut named: Vec<((bool, usize), usize)> = (0..tables.len())
        .filter(|i| !sent.contains(i))
        .filter_map(|i| {
            let by = applying.iter().filter_map(|(shared, unit)| Some((names(tables[i], unit)?, *shared)));
            Some((by.max()?, i))
        })
        .collect();
    named.sort_by_key(|&(best, i)| (Reverse(best), Reverse(scores[i]), i));
    named.into_iter().take(RULE_TABLES).map(|(_, i)| i).collect()
}

/// The words of each rule: the description split at blank lines, headings and list items (the lines that follow
/// belong to the item), and each glossary entry.
fn rule_units(doc: &KnowledgeModel) -> Vec<Vec<String>> {
    let mut units = Vec::new();
    let mut unit = String::new();
    for line in doc.description.lines().map(str::trim) {
        let heading = line.starts_with('#');
        if line.is_empty() || heading || starts_item(line) {
            units.push(std::mem::take(&mut unit));
        }
        unit.push(' ');
        unit.push_str(line);
        if heading {
            units.push(std::mem::take(&mut unit));
        }
    }
    units.push(unit);
    units.extend(doc.glossary.iter().map(term_line));
    units.iter().map(|u| words(u)).collect()
}

/// A line starting `-`, `*`, or a number and a dot.
fn starts_item(line: &str) -> bool {
    let after = line.trim_start_matches(|c: char| c.is_ascii_digit());
    line.starts_with(['-', '*']) || after.len() < line.len() && (after == "." || after.starts_with(". "))
}

/// Whether a rule names a table: `Some(true)` by two words next to each other in its name or meaning and, in that
/// order, in the rule; `Some(false)` by a name or meaning of one word that the rule has.
fn names(table: &TableInfo, unit: &[String]) -> Option<bool> {
    let mut found = None;
    for own in [words(&table.name), words(&table.meaning)] {
        if own.windows(2).any(|pair| unit.windows(2).any(|other| pair == other)) {
            return Some(true);
        }
        if let [one] = own.as_slice()
            && unit.contains(one)
        {
            found = Some(false);
        }
    }
    found
}

/// The tables not in `sent` with a link to one that is: those linked to the most of them first, then by name.
fn neighbours(links: &[(usize, usize)], sent: &[usize]) -> Vec<usize> {
    let mut near: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for &(a, b) in links {
        for (from, to) in [(a, b), (b, a)] {
            if sent.contains(&to) && !sent.contains(&from) {
                near.entry(from).or_default().insert(to);
            }
        }
    }
    let mut found: Vec<usize> = near.keys().copied().collect();
    found.sort_by_key(|i| Reverse(near[i].len()));
    found
}

/// A column ending `_cd` that no join starts or ends at.
fn has_unjoined_code(doc: &KnowledgeModel, table: &TableInfo) -> bool {
    let name = table_name(table);
    table.columns.iter().filter(|c| !c.excluded && c.name.to_lowercase().ends_with("_cd")).any(|c| {
        let id = format!("{name}.{}", c.name);
        !joins_in_use(doc).any(|j| j.from == id && !hidden(doc, &j.to) || j.to == id && !hidden(doc, &j.from))
    })
}

/// Two text key columns, a text column, and no join out: the shape of a table of codes and what they mean.
fn is_code_table(doc: &KnowledgeModel, table: &TableInfo) -> bool {
    let name = table_name(table);
    let columns = || table.columns.iter().filter(|c| !c.excluded);
    let is_text = |c: &ColumnInfo| ["text", "char"].iter().any(|kind| c.type_name.to_lowercase().contains(kind));
    let joins_out = columns().any(|c| {
        let id = format!("{name}.{}", c.name);
        joins_in_use(doc).any(|j| j.from == id && !hidden(doc, &j.to))
    });
    let keys = columns().filter(|c| c.pk).count();
    keys == 2 && columns().all(|c| !c.pk || is_text(c)) && columns().any(|c| !c.pk && is_text(c)) && !joins_out
}

pub fn build(doc: &KnowledgeModel, tables: &[&TableInfo]) -> String {
    let mut sorted = tables.to_vec();
    sorted.sort_by(|a, b| ordinal(&table_name(a), &table_name(b)));
    assemble(&table_blocks(doc, &sorted), &doc.description, &all_terms(doc))
}

fn table_blocks(doc: &KnowledgeModel, tables: &[&TableInfo]) -> Vec<String> {
    tables.iter().map(|t| render(doc, t, None)).collect()
}

fn all_terms(doc: &KnowledgeModel) -> Vec<&GlossaryTerm> {
    doc.glossary.iter().collect()
}

/// "view name -- meaning (notes)" and a line per column. Never its SQL. `meanings`: those of its columns too.
fn render_view(view: &ViewInfo, meanings: bool) -> String {
    let notes: Vec<String> = view.notes.iter().map(|note| clean(note)).collect();
    let mut about = clean(&view.meaning);
    if !notes.is_empty() {
        let gap = if about.is_empty() { "" } else { " " };
        about = format!("{about}{gap}({})", notes.join("; "));
    }
    let mut text = format!("view {}", clean_name(&view.name));
    if !about.is_empty() {
        text.push_str(" -- ");
        text.push_str(&about);
    }
    text.push('\n');
    for column in &view.columns {
        text.push_str(&format!("  {}", clean_name(&column.name)));
        if !column.type_name.is_empty() {
            text.push(' ');
            text.push_str(&clean_type(&column.type_name));
        }
        if meanings && !column.meaning.is_empty() {
            text.push_str(" -- ");
            text.push_str(&clean(&column.meaning));
        }
        text.push('\n');
    }
    text
}

fn assemble(tables: &[String], description: &str, glossary: &[&GlossaryTerm]) -> String {
    let mut text = format!("<schema>\n{}</schema>", tables.concat());
    if !description.is_empty() {
        text.push_str(&format!("\n<description>\n{}\n</description>", description.replace('<', "‹")));
    }
    if !glossary.is_empty() {
        let mut terms = glossary.to_vec();
        terms.sort_by(|a, b| ordinal(&a.term, &b.term));
        let lines: Vec<String> = terms.into_iter().map(term_line).collect();
        text.push_str(&format!("\n<glossary>\n{}\n</glossary>", lines.join("\n")));
    }
    text
}

fn term_line(g: &GlossaryTerm) -> String {
    format!("{}: {}", clean(&g.term), clean(&g.meaning))
}

/// "table schema.name", what a block of `render` is sorted by.
fn heading(block: &str) -> &str {
    let line = block.lines().next().unwrap_or_default();
    line.split_once(" -- ").map_or(line, |(name, _)| name)
}

/// What a repair may be told exists (PLAN.md 11.3, step 1b, A2): one line per table of `tables` that `sql` names, then per
/// table one join from those, the ones joining more of them first. Whole lines up to `REPAIR_CHARS`; empty when `sql`
/// names none. `views`, those sent, have a line each before the tables, always (step 4): without them the list would not
/// be all that exists. They are listed when any table is, when `sql` names one, and when no table was sent.
pub fn columns_for_repair(doc: &KnowledgeModel, tables: &[&TableInfo], views: &[&ViewInfo], sql: &str) -> String {
    let sql = sql.to_lowercase();
    let used: HashSet<&str> = sql.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
    let mut sorted: Vec<&TableInfo> = tables.iter().copied().filter(|t| !t.excluded).collect();
    sorted.sort_by(|a, b| ordinal(&table_name(a), &table_name(b)));
    let (mut listed, others): (Vec<&TableInfo>, Vec<&TableInfo>) =
        sorted.into_iter().partition(|t| used.contains(t.name.to_lowercase().as_str()));

    let named: HashSet<String> = listed.iter().map(|t| table_name(t)).collect();
    let joined_to = |name: &str| {
        let ends = joins_in_use(doc).filter(|j| !hidden(doc, &j.from) && !hidden(doc, &j.to));
        let to: HashSet<&str> = ends
            .filter_map(|j| match (table_of(&j.from), table_of(&j.to)) {
                (from, to) if from == name && named.contains(to) => Some(to),
                (from, to) if to == name && named.contains(from) => Some(from),
                _ => None,
            })
            .collect();
        to.len()
    };
    let mut near: Vec<(usize, &TableInfo)> =
        others.into_iter().map(|t| (joined_to(&table_name(t)), t)).filter(|(count, _)| *count > 0).collect();
    near.sort_by_key(|(count, _)| Reverse(*count));
    listed.extend(near.into_iter().map(|(_, table)| table));

    let named_view = views.iter().any(|v| used.contains(v.name.to_lowercase().as_str()));
    let lines: Vec<String> = if named_view || tables.is_empty() || !listed.is_empty() {
        views.iter().map(|view| view_line(view)).collect()
    } else {
        Vec::new()
    };
    let mut text = lines.join("\n");
    for table in listed {
        let line = column_line(doc, table);
        let added = length(&line) + usize::from(!text.is_empty());
        if length(&text) + added > REPAIR_CHARS {
            continue;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&line);
    }
    text
}

/// "v_name: col, col"
fn view_line(view: &ViewInfo) -> String {
    let columns: Vec<String> = view.columns.iter().map(|column| clean_name(&column.name)).collect();
    format!("{}: {}", clean_name(&view.name), columns.join(", "))
}

/// "schema.table: col, col (-> other.table.col)"
fn column_line(doc: &KnowledgeModel, table: &TableInfo) -> String {
    let name = table_name(table);
    let columns: Vec<String> = table
        .columns
        .iter()
        .filter(|c| !c.excluded)
        .map(|column| {
            let id = format!("{name}.{}", column.name);
            let mut to: Vec<&str> =
                joins_in_use(doc).filter(|j| j.from == id && !hidden(doc, &j.to)).map(|j| j.to.as_str()).collect();
            to.sort_by(|a, b| ordinal(a, b));
            to.iter().fold(clean_name(&column.name), |text, to| format!("{text} (-> {})", clean_end(to)))
        })
        .collect();
    format!("{}: {}", shown_name(table), columns.join(", "))
}

/// What rule 7 leaves out of a table that does not fit: of a column that matches no word and is no key.
#[derive(Clone, Copy)]
struct Trim<'a> {
    asked: &'a HashSet<String>,
    /// The value list too, not only the meaning.
    values: bool,
}

fn render(doc: &KnowledgeModel, table: &TableInfo, trim: Option<Trim>) -> String {
    // The raw name finds the joins; only the cleaned one is written.
    let name = table_name(table);
    let mut text = format!("table {}", shown_name(table));
    let parts: Vec<&str> = [&table.meaning, &table.usage].into_iter().filter(|s| !s.is_empty()).map(String::as_str).collect();
    let about = clean(&parts.join(". "));
    if !about.is_empty() {
        text.push_str(" -- ");
        text.push_str(&about);
    }
    text.push('\n');
    for column in table.columns.iter().filter(|c| !c.excluded) {
        let id = format!("{name}.{}", column.name);
        let (type_name, key) = (clean_type(&column.type_name), if column.pk { " pk" } else { "" });
        text.push_str(&format!("  {} {type_name}{key}", clean_name(&column.name)));
        let mut joins: Vec<_> = joins_in_use(doc).filter(|j| j.from == id).collect();
        joins.sort_by(|a, b| ordinal(&a.to, &b.to));
        for join in joins.iter().filter(|j| !hidden(doc, &j.to)) {
            let guessed = if join.confirmed { "" } else { ", guessed" };
            text.push_str(&format!(" -> {} ({}{guessed})", clean_end(&join.to), clean_name(&join.kind)));
        }
        let spare = trim.filter(|t| {
            !column.pk
                && joins.is_empty()
                && !joins_in_use(doc).any(|j| j.to == id)
                && !column_words(column).iter().any(|w| t.asked.contains(w))
        });
        if !column.meaning.is_empty() && spare.is_none() {
            text.push_str(" -- ");
            text.push_str(&clean(&column.meaning));
        }
        if !column.values.is_empty() && !spare.is_some_and(|t| t.values) {
            let mut values: Vec<_> = column.values.iter().collect();
            values.sort_by(|a, b| ordinal(a.0, b.0));
            let list: Vec<String> = values.iter().map(|(k, v)| format!("{}={}", clean(k), clean(v))).collect();
            text.push_str(&format!(" [{}]", list.join(", ")));
        }
        text.push('\n');
    }
    text
}

/// A join to a table or column the user left out is not mentioned.
fn hidden(doc: &KnowledgeModel, column_id: &str) -> bool {
    let owner = table_of(column_id);
    doc.tables.iter().any(|t| {
        let name = table_name(t);
        name == owner && (t.excluded || t.columns.iter().any(|c| c.excluded && column_id == format!("{name}.{}", c.name)))
    })
}

fn table_of(column_id: &str) -> &str {
    &column_id[..column_id.rfind('.').unwrap_or(0)]
}

/// Characters of a type name that reach a prompt: two quoted names of the usual length and a size.
const MAX_TYPE: usize = 150;

/// A type name as it goes into a prompt, whether it was read from a database or from a file.
fn clean_type(type_name: &str) -> String {
    clean(type_name).chars().take(MAX_TYPE).collect()
}

/// Characters of a name that reach a prompt: the longest either database allows.
const MAX_NAME: usize = 128;
/// A join end is a schema, a table and a column name with two dots.
const MAX_END: usize = 3 * MAX_NAME + 2;

/// A name comes from a database or a file, like any other text: cleaned, and no longer than a real one.
fn clean_name(name: &str) -> String {
    clean(name).chars().take(MAX_NAME).collect()
}

fn clean_end(column_id: &str) -> String {
    clean(column_id).chars().take(MAX_END).collect()
}

/// `table_name` as a prompt writes it.
fn shown_name(table: &TableInfo) -> String {
    format!("{}.{}", clean_name(&table.schema), clean_name(&table.name))
}

pub(crate) fn breaks_line(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Uploaded text must not be able to close a block or start a new line, by any control or line separator character.
fn clean(value: &str) -> String {
    value.replace(breaks_line, " ").replace('<', "‹")
}
