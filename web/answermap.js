// The answer map in "Used in this answer" (map.js draws). usedInAnswer() in names.js calls answerMapKey(sql, doc) and
// answerMap(tables, sql, doc): `tables` as namedInSql() gives them, `sql` the text now in the editor, `doc` the
// knowledge document. The key is a string of all that changes the map besides the names and the stored joins.
function answerMapKey(sql, doc) {
  return '';
}

// Returns the map as one element, or nothing when there is none. Called again after a join is marked.
function answerMap(tables, sql, doc) {
  return null;
}
