import 'package:collection/collection.dart';
import 'study_entry.dart';

/// Same closed field bindings as Kotlin's studyForms. A server response
/// controls order and the Tags slot, never widget types or editor actions.
class StudyForms {
  const StudyForms._(this._fields);
  static const defaults = StudyForms._({
    EntryFormat.note: ['Thought', 'Tags'],
    EntryFormat.reflection: ['Idea', 'Reason', 'Tags'],
    EntryFormat.flashcard: ['Question', 'Answer', 'Tags'],
  });
  final Map<EntryFormat, List<String>> _fields;
  Iterable<EntryFormat> get formats => _fields.keys;
  bool tags(EntryFormat format) => _fields[format]!.contains('Tags');

  static StudyForms parse(Object? wire) {
    if (wire is! Map) return defaults;
    final parsed = <EntryFormat, List<String>>{};
    for (final e in wire.entries) {
      final format = switch (e.key) {
        'note' => EntryFormat.note,
        'reflection' => EntryFormat.reflection,
        'card' => EntryFormat.flashcard,
        _ => null,
      };
      if (format == null) continue;
      final slots = e.value;
      if (slots is! List ||
          slots.any((s) => s is! String) ||
          slots.toSet().length != slots.length) {
        return defaults;
      }
      final fields = List<String>.from(slots);
      if (!const IterableEquality<String>().equals(
        fields.where((s) => s != 'Tags'),
        defaults._fields[format]!.where((s) => s != 'Tags'),
      )) {
        return defaults;
      }
      parsed[format] = fields;
    }
    return parsed.length == EntryFormat.values.length
        ? StudyForms._(parsed)
        : defaults;
  }
}

typedef EntryHint = ({int from, int to, List<String> choices});
final _word = RegExp(r'[\p{L}\p{N}_-]', unicode: true);
final _prefix = RegExp(r'[\p{L}\p{N}_]', unicode: true);

EntryHint? entryHint(
  String text,
  int cursor,
  List<String> people,
  List<String> tags,
) {
  if (cursor < 1 || cursor > text.length) return null;
  var at = cursor;
  while (at > 0 && _word.hasMatch(text[at - 1])) {
    at--;
  }
  if (at == 0 || at > 1 && _prefix.hasMatch(text[at - 2])) return null;
  final typed = text.substring(at, cursor).toLowerCase();
  final choices = switch (text[at - 1]) {
    '@' =>
      people
          .where(
            (p) => p
                .toLowerCase()
                .split(' ')
                .any((part) => part.startsWith(typed)),
          )
          .map((p) => '@$p'),
    '#' =>
      tags
          .where((tag) => tag.startsWith(typed) && tag != typed)
          .map((tag) => '#$tag'),
    _ => const <String>[],
  };
  final options = choices.take(5).toList();
  return options.isEmpty ? null : (from: at - 1, to: cursor, choices: options);
}
