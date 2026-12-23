typedef TieNode = ({String id, String name, String detail, String line});
typedef TieLink = ({
  String from,
  String to,
  String label,
  bool cause,
  bool imagined,
});

List<String> tieOrder(
  List<TieNode> nodes,
  String? focus,
  List<String> before, {
  required bool ring,
}) {
  final known = [for (final node in nodes) node.id];
  if (ring) return known;
  final kept = [
    for (final id in before)
      if (known.contains(id)) id,
    for (final id in known)
      if (!before.contains(id)) id,
  ];
  if (focus == null || !kept.remove(focus)) return kept;
  return [focus, ...kept];
}

String tieLabel(List<TieLink> links, String focus, String other) {
  for (final link in links) {
    if (link.from == focus && link.to == other ||
        link.to == focus && link.from == other) {
      return link.label;
    }
  }
  return '';
}
