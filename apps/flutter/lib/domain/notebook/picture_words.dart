import '../wire_values.dart' show Json;
import 'block.dart';

enum WordRole { title, name, detail, link, line }

typedef PictureWord = ({List<Object> path, String text, WordRole role});

const _roles = {
  'title': WordRole.title,
  'line': WordRole.line,
  'told': WordRole.line,
  'name': WordRole.name,
  'detail': WordRole.detail,
  'label': WordRole.link,
  'words': WordRole.line,
  'one': WordRole.name,
  'many': WordRole.name,
};
const _books = {'chapters', 'moments', 'control'};

Json? pictureOf(PageBlock block) => switch (block.fields) {
  {'messages': final List<Object?> _} => block.fields,
  {'picture': {'messages': final List<Object?> _}} =>
    block.fields['picture'] as Json,
  _ => null,
};

(Json, List<Object>)? _model(PageBlock block) {
  final picture = pictureOf(block);
  if (picture == null) return null;
  final root = identical(picture, block.fields)
      ? const <Object>[]
      : const <Object>['picture'];
  for (final (i, message) in (picture['messages'] as List).indexed) {
    if (message case {'createSurface': {'dataModel': final Json model}}) {
      return (model, [...root, 'messages', i, 'createSurface', 'dataModel']);
    }
  }
  return null;
}

List<PictureWord> pictureWords(PageBlock block) {
  final found = _model(block);
  if (found == null) return const [];
  final (model, root) = found;
  final words = <PictureWord>[];
  void look(Object? at, List<Object> path) {
    if (at is List) {
      for (final (i, value) in at.indexed) {
        look(value, [...path, i]);
      }
    } else if (at is Map) {
      for (final MapEntry(:key, :value) in at.entries) {
        final role = _roles[key];
        if (value is String) {
          if (role != null && value.trim().isNotEmpty) {
            words.add((path: [...path, '$key'], text: value, role: role));
          }
        } else if (!_books.contains(key)) {
          look(value, [...path, '$key']);
        }
      }
    }
  }

  look(model, root);
  return words;
}

Object? _set(Object? at, List<Object> path, String text) {
  if (path.isEmpty) return text;
  final rest = path.sublist(1);
  return switch (at) {
    final List<Object?> rows => [
      for (final (i, value) in rows.indexed)
        i == path.first ? _set(value, rest, text) : value,
    ],
    final Map<Object?, Object?> row => <String, dynamic>{
      for (final MapEntry(:key, :value) in row.entries)
        '$key': key == path.first ? _set(value, rest, text) : value,
    },
    _ => at,
  };
}

PageBlock withPictureWords(PageBlock block, Map<int, String> changed) {
  final words = pictureWords(block);
  var fields = block.fields;
  var text = block.text;
  for (final MapEntry(key: i, value: next) in changed.entries) {
    if (i >= words.length || next.trim().isEmpty) continue;
    final before = words[i].text;
    if (before == next) continue;
    fields = _set(fields, words[i].path, next)! as Json;
    text = text.replaceAll(before, next);
  }
  return block.copy(text: text, fields: fields);
}

List<List<String>> tableCells(PageBlock block) => [
  if (block.fields['cells'] case final List<Object?> rows)
    for (final row in rows)
      if (row is List) [for (final cell in row) '$cell'],
];

PageBlock withCells(PageBlock block, List<List<String>> cells) => block.copy(
  text: [for (final row in cells) row.join(' | ')].join('\n'),
  fields: {...block.fields, 'cells': cells},
);
