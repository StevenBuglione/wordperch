import 'package:collection/collection.dart';
import '../note_facts.dart';

const studyMarkers = {'flashcard', 'reflection', 'explanation', 'recap'};
bool marked(NoteFacts note) => RegExp(
  r'\n\n#(flashcard|reflection|explanation|recap)$',
).hasMatch(note.body);
bool selectable(NoteFacts n) =>
    n.note['revision'] is int &&
    n.note['bookId'] is String &&
    const {'note', 'highlight'}.contains(n.note['kind']);

class NoteSelection {
  NoteSelection(Iterable<NoteFacts> selected, this.notebook)
    : notes = selected.where(selectable).toList(growable: false);
  final List<NoteFacts> notes;
  final NoteCatalog notebook;
  late final byId = {for (final n in notes) n.id: n};
}

String clip(String value, [int max = 60]) {
  final text = value.trim().replaceAll(RegExp(r'\s+'), ' ');
  return text.length <= max ? text : '${prefix(text, max - 1).trimRight()}…';
}

String prefix(String s, int limit) {
  if (s.length <= limit) return s;
  final last = s.codeUnitAt(limit - 1);
  return s.substring(0, last >= 0xd800 && last <= 0xdbff ? limit - 1 : limit);
}

String normal(String s) => s
    .toLowerCase()
    .replaceAll(RegExp(r'[^\p{L}\p{N}]+', unicode: true), ' ')
    .trim();

class ProposalPart {
  const ProposalPart(
    this.kind,
    this.note, {
    this.other,
    this.text = '',
    this.answer,
    this.sources = const [],
  });
  final String kind, note, text;
  final String? other, answer;
  final List<String> sources;
}

typedef ProposalDraft = ({String layout, List<ProposalPart> parts});

final _common =
    'about after again their there these those where which while would could should being other every still through before never something that this with from have were when what they them then than into went said does came will your just like only also back some more very been here over'
        .split(' ')
        .toSet();
Set<String> _words(NoteFacts note) => RegExp(r'[\p{L}]{4,}', unicode: true)
    .allMatches('${note.prose} ${note.quote}'.toLowerCase())
    .map((m) => m[0]!)
    .whereNot(_common.contains)
    .toSet();

/// Port of LocalProposer. Only the selected notes supply text for changes.
/// As in Kotlin, the wider notebook supplies local tag frequency counts.
ProposalDraft proposeLocally(NoteSelection selection) {
  final parts = <ProposalPart>[];
  final notes = selection.notes.whereNot(marked).toList();
  if (notes.length >= 2) {
    final a = notes.first, b = notes[1];
    final shared = maxBy(
      _words(a).intersection(_words(b)),
      (word) => word.length,
    );
    if (shared != null) {
      parts.add(
        ProposalPart(
          'Link',
          a.id,
          other: b.id,
          text: shared,
          sources: [a.id, b.id],
        ),
      );
    }
  }
  final counts = <String, int>{};
  for (final note in selection.notebook.entries) {
    for (final tag in note.tags.whereNot(studyMarkers.contains)) {
      counts[tag] = (counts[tag] ?? 0) + 1;
    }
  }
  for (final note in notes) {
    final text = normal('${note.prose} ${note.quote}');
    final tag = maxBy(
      counts.keys.where(
        (t) =>
            counts[t]! >= 2 &&
            !note.tags.contains(t) &&
            text.contains(t.replaceAll('-', ' ')),
      ),
      (t) => counts[t]!,
    );
    if (tag != null) {
      parts.add(ProposalPart('Tag', note.id, text: tag, sources: [note.id]));
      break;
    }
  }
  final placed = notes.where((n) => n.passage != null).toList();
  if (placed.length >= 2) {
    int chapter(NoteFacts n) =>
        int.tryParse(n.location.replaceFirst(RegExp('^Chapter '), '')) ??
        0x7fffffff;
    final sorted = placed.sorted((a, b) => chapter(a).compareTo(chapter(b)));
    final lines = sorted
        .map(
          (n) =>
              '${n.location.isEmpty ? n.book : n.location}: “${clip(n.quote, 90)}”',
        )
        .join(' ');
    parts.add(
      ProposalPart(
        'Summary',
        sorted.first.id,
        text: prefix(lines, 600),
        sources: sorted.map((n) => n.id).toList(),
      ),
    );
  }
  final question = placed.firstWhereOrNull((n) => n.prose.trim().endsWith('?'));
  if (question != null) {
    parts.add(
      ProposalPart(
        'Flashcard',
        question.id,
        text: clip(question.prose, 300),
        answer: prefix(question.quote.trim(), 300),
        sources: [question.id],
      ),
    );
  }
  final layout = parts.isEmpty
      ? ''
      : 'root = Stack([${parts.map((p) => "${p.kind}()").join(", ")}])';
  return (parts: parts, layout: layout);
}
