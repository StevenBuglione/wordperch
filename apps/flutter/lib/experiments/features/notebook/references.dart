import '../../../ui/editor/paper.dart';
import 'note.dart';

Fields citation(Note n) => {
  'id': n.id,
  'name': n.name,
  'book': n.book,
  'chapter': n.chapter,
  'excerpt': n.source.isNotEmpty ? n.source : n.body.text,
};
Piece backlink(Note n) =>
    Piece(BlockKind.link, content: n.name, meta: citation(n));
Piece excerpt(int book, int chapter, String words) => Piece(
  BlockKind.passage,
  content: words,
  meta: {'book': book, 'chapter': chapter},
);

enum VisualMode {
  comparison('Comparison'),
  timeline('Timeline'),
  map('Idea map');

  const VisualMode(this.label);
  final String label;
}

class ResearchMap {
  ResearchMap(this.title, this.mode, this.sources, this.edges);
  factory ResearchMap.of(
    List<Note> notes, {
    String title = 'Related ideas',
    VisualMode mode = VisualMode.comparison,
  }) {
    final sources = notes.toSet().map(citation).toList();
    return ResearchMap(title, mode, sources, [
      for (int i = 1; i < sources.length; i++) (0, i, 'Connects to'),
    ]);
  }
  factory ResearchMap.read(Piece block) {
    final b = block.meta;
    return ResearchMap(
      b['title'] as String,
      VisualMode.values.byName(b['mode'] as String),
      [
        for (final s in b['sources'] as List)
          Map<String, dynamic>.from(s as Map),
      ],
      [
        for (final e in (b['edges'] as List).cast<List<Object?>>())
          (e[0] as int, e[1] as int, e[2] as String),
      ],
    );
  }
  final List<Fields> sources;
  final List<(int, int, String)> edges;
  String title;
  VisualMode mode;
  bool connect(int from, int to, String label) {
    final v = label.trim();
    if (v.isEmpty ||
        from == to ||
        from < 0 ||
        to < 0 ||
        from >= sources.length ||
        to >= sources.length ||
        edges.any(
          (e) =>
              e.$1 == from &&
              e.$2 == to &&
              e.$3.toLowerCase() == v.toLowerCase(),
        )) {
      return false;
    }
    edges.add((from, to, v));
    return true;
  }

  bool include(Note value) {
    if (sources.any((s) => s['id'] == value.id)) return false;
    sources.add(citation(value));
    return true;
  }

  Piece get block => Piece(
    BlockKind.research,
    content: [
      title,
      for (final item in sources)
        '${item["name"]} · ${item["excerpt"]} ${item["annotation"] ?? ""}',
      for (final (from, to, label) in edges)
        '${sources[from]["name"]} $label ${sources[to]["name"]}',
    ].join('\n'),
    meta: {
      'mode': mode.name,
      'title': title,
      'sources': sources,
      'edges': [
        for (final (from, to, label) in edges) [from, to, label],
      ],
    },
  );
}
