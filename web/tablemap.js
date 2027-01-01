// The table map on "Your tables" (map.js draws). review() in review.js calls tableMap(doc, workspace, openTable).
// `doc` is the knowledge document, edited in place just before a save: redraw() is called only after a save went through.
// openTable({ schema, name }) opens that table's description in the list below and moves the focus to it.
// Returns nothing while there is no map, else { node: the card, show(table) for "Show on map", redraw() }.
function tableMap(doc, workspace, openTable) {
  return null;
}
