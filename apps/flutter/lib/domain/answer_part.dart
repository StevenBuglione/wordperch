import 'package:collection/collection.dart';
import '../data/api.dart';
import '../data/discovery.dart' show items;

List<String> _strings(Object? values) =>
    List<String>.from(values as List? ?? []);

/// The built-in views supplied by the existing book endpoint. Pinned views
/// retain the original wire object for use by either version of the reader.
class AnswerPart {
  AnswerPart(this.raw)
    : id = raw['id'] as String,
      title = raw['title'] as String,
      kind = raw['kind'] as String,
      caption = raw['caption'] as String?,
      columns = _strings(raw['columns']),
      rows = (raw['rows'] as List? ?? []).map(_strings).toList(),
      bars = [
        for (final b in items(raw, 'bars'))
          (label: b['label'] as String, value: b['value'] as int),
      ],
      notes = [
        for (final n in items(raw, 'notes'))
          (
            chapter: n['chapter'] as int?,
            quote: n['quote'] as String,
            body: n['body'] as String,
          ),
      ],
      quiz = [
        for (final q in items(raw, 'quiz'))
          (
            question: q['question'] as String,
            choices: _strings(q['choices']),
            correct: q['answer'] as int,
            explain: q['explain'] as String,
          ),
      ],
      tabs = [
        for (final t in items(raw, 'tabs'))
          (
            name: t['name'] as String,
            entries: [
              for (final e in items(t, 'entries'))
                (term: e['term'] as String, detail: e['detail'] as String),
            ],
          ),
      ];
  final Json raw;
  final String id, title, kind;
  final String? caption;
  final List<String> columns;
  final List<List<String>> rows;
  final List<({String label, int value})> bars;
  final List<({int? chapter, String quote, String body})> notes;
  final List<
    ({String question, List<String> choices, int correct, String explain})
  >
  quiz;
  final List<({String name, List<({String term, String detail})> entries})>
  tabs;
  int? get through => int.tryParse(
    RegExp(r'Chapter (\d+)').firstMatch(caption ?? '')?.group(1) ?? '',
  );
  String _cell(List<String> row, int column) =>
      row.elementAtOrNull(column) ?? '';
  static final _nonDigits = RegExp(r'[^0-9]');
  bool numeric(int column) => rows.every(
    (row) => _cell(row, column).replaceAll(_nonDigits, '').isNotEmpty,
  );
  List<List<String>> sorted(int? column, bool down) {
    if (column == null) return rows;
    final byNumber = numeric(column);
    final ordered = rows.toList();
    int number(String value) =>
        int.tryParse(value.replaceAll(_nonDigits, '')) ?? 0;
    mergeSort<List<String>>(
      ordered,
      compare: (a, b) {
        final x = _cell(a, column), y = _cell(b, column);
        final result = byNumber
            ? number(x).compareTo(number(y))
            : x.toLowerCase().compareTo(y.toLowerCase());
        return down ? -result : result;
      },
    );
    return ordered;
  }
}
