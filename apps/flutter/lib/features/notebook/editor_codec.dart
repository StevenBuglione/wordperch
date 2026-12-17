import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'paper.dart';

/// AppFlowy node identifiers are local to one editor session.
const _types = {
  BlockKind.paragraph: af.ParagraphBlockKeys.type,
  BlockKind.heading: af.HeadingBlockKeys.type,
  BlockKind.list: af.BulletedListBlockKeys.type,
  BlockKind.ordered: af.NumberedListBlockKeys.type,
  BlockKind.checklist: af.TodoListBlockKeys.type,
  BlockKind.callout: af.QuoteBlockKeys.type,
  BlockKind.divider: af.DividerBlockKeys.type,
};
String component(BlockKind kind) => _types[kind] ?? 'notebook_${kind.name}';
BlockKind kindOf(af.Node node) => BlockKind.values.firstWhere(
  (k) => component(k) == node.type,
  orElse: () => BlockKind.paragraph,
);
const _marks = {
  'bold',
  'italic',
  'underline',
  'strikethrough',
  'code',
  'font_color',
  'background_color',
  'href',
};
Fields _attributes(Map<dynamic, dynamic> values) => {
  for (final e in values.entries)
    if (_marks.contains(e.key) && (e.value is String || e.value is bool))
      e.key as String: e.value,
};
af.Node toNode(Piece block) {
  final k = block.kind;
  final delta = af.Delta();
  var index = 0;
  for (final r in block.runs) {
    final end = r['end'];
    if (end is! int || end <= index || end > block.content.length) continue;
    delta.insert(
      block.content.substring(index, end),
      attributes: _attributes(r['marks'] as Map? ?? {}),
    );
    index = end;
  }
  if (index < block.content.length) {
    delta.insert(block.content.substring(index));
  }
  return af.Node(
    type: component(k),
    attributes: {
      if (k.custom) ...{
        'fallback': block.content,
        'fields': block.meta,
      } else if (k != BlockKind.divider)
        'delta': delta.toJson(),
      if (k == BlockKind.heading) 'level': block.meta['level'] ?? 2,
      if (k == BlockKind.checklist) 'checked': block.meta['checked'] ?? false,
      if (block.meta['proposal'] is String) 'proposal': block.meta['proposal'],
    },
    children: block.children.map(toNode).toList(),
  );
}

Piece fromNode(af.Node node) {
  final kind = kindOf(node), attr = node.attributes;
  if (kind.custom) {
    return Piece(
      kind,
      content: attr['fallback'] as String? ?? '',
      meta: Map<String, dynamic>.from(attr['fields'] as Map? ?? {}),
    );
  }
  final runs = <Fields>[];
  var text = '';
  for (final op in node.delta?.toJson() ?? []) {
    final s = op['insert'];
    if (s is! String) continue;
    text += s;
    final marks = _attributes(op['attributes'] as Map? ?? {});
    runs.add({'end': text.length, if (marks.isNotEmpty) 'marks': marks});
  }
  return Piece(
    kind,
    content: text,
    meta: {
      for (final k in ['level', 'checked', 'proposal'])
        if (attr.containsKey(k)) k: attr[k],
    },
    runs: runs.length == 1 && runs.first.length == 1 ? const [] : runs,
    children: node.children.map(fromNode).toList(),
  );
}

af.Document editorDocument(Paper content) => af.Document(
  root: af.Node(
    type: 'page',
    children: content.parts.isEmpty
        ? [af.paragraphNode()]
        : content.parts.map(toNode).toList(),
  ),
);
