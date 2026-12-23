typedef TieNode = ({String id, String name, String detail, String line});
typedef TieLink = ({
  String from,
  String to,
  String label,
  bool cause,
  bool imagined,
});

typedef TieScene = ({String? head, List<String> beside, List<String> resting});

TieScene tieScene(
  List<TieNode> nodes,
  List<TieLink> links,
  String? focus, {
  Set<String> lit = const {},
  String? open,
  bool ring = false,
  int most = 4,
}) {
  final known = [for (final node in nodes) node.id];
  if (known.isEmpty) return (head: null, beside: const [], resting: const []);
  List<String> without(Iterable<String> shown) => [
    for (final id in known)
      if (!shown.contains(id)) id,
  ];
  if (open != null && known.contains(open)) {
    return (head: open, beside: const [], resting: without([open]));
  }
  final wanted = [
    for (final id in known)
      if (lit.contains(id)) id,
  ];
  final large = wanted.isEmpty ? known : wanted;
  int joined(String id) => links
      .where(
        (link) =>
            link.from == id && large.contains(link.to) ||
            link.to == id && large.contains(link.from),
      )
      .length;
  final cause = ring && wanted.length == 2
      ? links
            .where(
              (link) => large.contains(link.from) && large.contains(link.to),
            )
            .firstOrNull
            ?.from
      : null;
  final head =
      cause ??
      (ring
          ? large.first
          : large.contains(focus)
          ? focus!
          : large.reduce((a, b) => joined(b) > joined(a) ? b : a));
  final beside = [
    for (final id in large)
      if (id != head) id,
  ].take(most).toList();
  return (head: head, beside: beside, resting: without([head, ...beside]));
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
