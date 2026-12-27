import 'package:collection/collection.dart';

import '../wire_values.dart' show Json, items;
import 'marks.dart';

enum LineKind {
  paragraph,
  heading,
  list,
  ordered,
  checklist,
  callout,
  divider,
  passage,
  link,
  character,
  table,
  research,
  prompt,
  picture;

  static LineKind? named(String wire) =>
      values.where((kind) => kind.name == wire).firstOrNull;

  bool get listed => this == list || this == ordered || this == checklist;
}

typedef PassageSpot = ({String? book, String href, int start, int end});

const _deep = DeepCollectionEquality();

class PageBlock {
  const PageBlock({
    required this.id,
    this.wire = 'paragraph',
    this.text = '',
    this.depth = 0,
    this.fields = const {},
    this.marks = const [],
    this.sources = const [],
    this.byAgent = false,
    this.revision = 0,
  });

  factory PageBlock.fromJson(Json json) => PageBlock(
    id: json['id'] as String,
    wire: json['kind'] as String? ?? 'paragraph',
    text: json['text'] as String? ?? '',
    depth: (json['depth'] as num?)?.toInt() ?? 0,
    fields: switch (json['fields']) {
      final Json fields => fields,
      _ => const {},
    },
    marks: readMarks(json['spans']),
    sources: items(json, 'sources'),
    byAgent: json['author'] == 'agent',
    revision: (json['revision'] as num?)?.toInt() ?? 0,
  );

  static const longest = 20000;

  final String id, wire, text;
  final int depth, revision;
  final Json fields;
  final List<Mark> marks;
  final List<Json> sources;
  final bool byAgent;

  LineKind? get kind => LineKind.named(wire);
  bool get checked => fields['checked'] == true;
  String get answer => switch (fields['answer']) {
    final String answer => answer,
    _ => '',
  };
  String? get linked => switch (fields['id']) {
    final String id => id,
    _ => null,
  };
  int? get chapter => [
    fields['chapter'],
    for (final source in sources) source['chapter'],
  ].whereType<num>().firstOrNull?.toInt();
  PassageSpot? get spot {
    for (final source in sources) {
      if (source case {
        'href': final String href,
        'start': final num start,
        'end': final num end,
      } when href.isNotEmpty) {
        return (
          book: source['book'] as String?,
          href: href,
          start: start.toInt(),
          end: end.toInt(),
        );
      }
    }
    return null;
  }

  bool get exact => kind == LineKind.passage && spot != null;
  bool get typed =>
      !exact &&
      switch (kind) {
        LineKind.divider ||
        LineKind.link ||
        LineKind.character ||
        LineKind.picture ||
        LineKind.table ||
        null => false,
        _ => true,
      };

  PageBlock written(String next) =>
      copy(text: next, marks: marksAfter(marks, text, next));

  PageBlock copy({
    String? id,
    LineKind? kind,
    String? text,
    int? depth,
    Json? fields,
    List<Mark>? marks,
    List<Json>? sources,
    bool? byAgent,
  }) => PageBlock(
    id: id ?? this.id,
    wire: kind?.name ?? wire,
    text: text ?? this.text,
    depth: depth ?? this.depth,
    fields: fields ?? this.fields,
    marks: marks ?? this.marks,
    sources: sources ?? this.sources,
    byAgent: byAgent ?? this.byAgent,
    revision: revision,
  );

  Json toInput() => {
    'id': id,
    'kind': wire,
    'text': text,
    if (depth > 0) 'depth': depth,
    if (fields.isNotEmpty) 'fields': fields,
    if (marks.isNotEmpty) 'spans': writeMarks(marks),
    if (sources.isNotEmpty) 'sources': sources,
  };

  Json toJson() => {
    ...toInput(),
    'author': byAgent ? 'agent' : 'reader',
    'revision': revision,
  };

  Json changedFrom(PageBlock was) {
    final rewritten = text != was.text;
    final restyled = !_deep.equals(writeMarks(marks), writeMarks(was.marks));
    return {
      if (wire != was.wire) 'kind': wire,
      if (rewritten) 'text': text,
      if (depth != was.depth) 'depth': depth,
      if (!_deep.equals(fields, was.fields)) 'fields': fields,
      if (restyled || rewritten && marks.isNotEmpty) 'spans': writeMarks(marks),
      if (!_deep.equals(sources, was.sources)) 'sources': sources,
    };
  }

  bool says(PageBlock other) => changedFrom(other).isEmpty;

  @override
  bool operator ==(Object other) =>
      other is PageBlock &&
      other.id == id &&
      other.byAgent == byAgent &&
      _deep.equals(other.toInput(), toInput());

  @override
  int get hashCode => Object.hash(id, wire, text);
}
