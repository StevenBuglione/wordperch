import 'dart:convert';

/// Portable reading notebook. No editor objects, API credentials or executable
/// widgets belong here. References always carry a readable, offline fallback.
enum BlockKind {
  paragraph('Paragraph'),
  heading('Heading'),
  list('List'),
  ordered('Numbered list'),
  checklist('Checklist'),
  callout('Callout'),
  divider('Divider'),
  passage('Book passage'),
  link('Link to note'),
  character('Link to character'),
  table('Table'),
  research('Research view'),
  prompt('Study question');

  const BlockKind(this.label);
  final String label;
  bool get custom => index >= passage.index;
}

typedef Fields = Map<String, dynamic>;

class Piece {
  Piece(
    this.kind, {
    this.content = '',
    this.meta = const {},
    this.runs = const [],
    this.children = const [],
  });
  final BlockKind kind;
  final String content;
  final Fields meta;
  final List<Fields> runs;
  final List<Piece> children;
  String get plain =>
      [content, for (final child in children) child.plain].join('\n');
  Fields toJson() => {
    'kind': kind.name,
    'text': content,
    if (meta.isNotEmpty) 'fields': meta,
    if (runs.isNotEmpty) 'spans': runs,
    if (children.isNotEmpty)
      'children': children.map((v) => v.toJson()).toList(),
  };
  factory Piece.fromJson(Fields value) {
    final kind = BlockKind.values
        .where((v) => v.name == value['kind'])
        .firstOrNull;
    final fallback = value['text'] as String? ?? '';
    if (kind == null) return Piece(BlockKind.paragraph, content: fallback);
    return Piece(
      kind,
      content: fallback,
      meta: Map.from(value['fields'] as Map? ?? {}),
      runs: [
        for (final run in value['spans'] as List? ?? [])
          Map<String, dynamic>.from(run as Map),
      ],
      children: [
        for (final child in value['children'] as List? ?? [])
          Piece.fromJson(child as Fields),
      ],
    );
  }
}

class Paper {
  Paper(Iterable<Piece> list) : parts = List.unmodifiable(list);
  final List<Piece> parts;
  factory Paper.text(String text) => Paper(
    text.split('\n').map((v) => Piece(BlockKind.paragraph, content: v)),
  );
  String get plain => parts.map((p) => p.plain).join('\n');

  /// Plain-text commands can change prose, never delete a citation, a table,
  /// a nested list or a research block. Use a structured edit for that.
  Paper? editProjection(String value) {
    final next = <Piece>[];
    final pending = <Piece>[];
    var at = 0;
    void write(String text) {
      final lines = text.split('\n');
      var left = 0, right = 0;
      while (left < pending.length &&
          left < lines.length &&
          pending[left].content == lines[left]) {
        next.add(pending[left++]);
      }
      while (right < pending.length - left &&
          right < lines.length - left &&
          pending[pending.length - right - 1].content ==
              lines[lines.length - right - 1]) {
        right++;
      }
      for (var i = left; i < lines.length - right; i++) {
        final before = i < pending.length - right ? pending[i] : null;
        next.add(
          Piece(
            before?.kind ?? BlockKind.paragraph,
            content: lines[i],
            meta: before?.meta ?? const {},
          ),
        );
      }
      next.addAll(pending.skip(pending.length - right));
      pending.clear();
    }

    for (final block in parts) {
      if (!block.kind.custom &&
          block.kind != BlockKind.divider &&
          block.children.isEmpty) {
        pending.add(block);
        continue;
      }
      final anchor = block.plain;
      var match = value.indexOf(anchor, at);
      while (match >= 0 &&
          (match > 0 && value[match - 1] != '\n' ||
              match + anchor.length < value.length &&
                  value[match + anchor.length] != '\n')) {
        if (match == value.length) return null;
        match = value.indexOf(anchor, match + 1);
      }
      if (match < 0) return null;
      if (match > at) write(value.substring(at, match - 1));
      pending.clear();
      next.add(block);
      at = match + anchor.length + 1;
    }
    if (at <= value.length) write(value.substring(at));
    return Paper(next);
  }

  String encode() => jsonEncode({
    'version': 1,
    'blocks': parts.map((e) => e.toJson()).toList(),
  });
  factory Paper.decode(String raw) {
    final fields = jsonDecode(raw) as Fields;
    if (fields['version'] != 1 || fields['blocks'] is! List) {
      throw const FormatException('Unsupported page version');
    }
    return Paper([
      for (final block in fields['blocks'] as List)
        Piece.fromJson(block as Fields),
    ]);
  }
}
