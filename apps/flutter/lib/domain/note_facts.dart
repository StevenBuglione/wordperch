import 'package:collection/collection.dart';

import 'note_markup.dart';
import 'study_entry.dart';
import 'study_shortcuts.dart';
import 'wire_values.dart';

enum NoteCategory { note, highlight, question, quote }

enum NoteOrder {
  recent,
  book,
  chapter;

  static NoteOrder parse(Object? name) =>
      values.where((e) => e.name.toUpperCase() == name).firstOrNull ?? recent;
}

final _tag = RegExp(r'#[\p{L}\p{N}_-]+', unicode: true);
final _letter = RegExp(r'[\p{L}\p{N}]', unicode: true);
final _trailing = RegExp(
  r'(?:\s+#[\p{L}\p{N}][\p{L}\p{N}_-]{0,39})+$',
  unicode: true,
);
final _digits = RegExp('[0-9]+');
final _words = RegExp(r'[\p{L}\p{N}]{4,}', unicode: true);
const _skip = {
  'what',
  'when',
  'where',
  'there',
  'that',
  'have',
  'their',
  'from',
  'only',
  'with',
  'about',
  'into',
  'some',
  'this',
  'they',
  'would',
  'could',
  'does',
  'were',
  'which',
  'your',
  'will',
  'chapter',
  'them',
  'then',
  'without',
  'because',
  'like',
  'other',
  'after',
  'before',
};
final _openEnd = RegExp(r'\n\s*---\s*$');
const _openingLength = 140;
const _markers = {'flashcard', 'reflection', 'explanation', 'recap'};

Set<String> noteTags(String body) {
  final tags = <String>{};
  for (final match in _tag.allMatches(body)) {
    if (match.start > 0) {
      final prev = body[match.start - 1];
      if ('_-&'.contains(prev) || _letter.hasMatch(prev)) continue;
    }
    final tag = match[0]!.substring(1);
    if (tag.length <= 40 && _letter.hasMatch(tag[0])) {
      tags.add(tag.toLowerCase());
    }
  }
  return tags;
}

String readingCopy(String value) =>
    value.trim().replaceFirst(_trailing, '').trimRight();

String _opening(String words) {
  if (words.length <= _openingLength) return words;
  final cut = words.lastIndexOf(' ', _openingLength);
  return cut > 0
      ? '${words.substring(0, cut)}…'
      : '${String.fromCharCodes(words.runes.take(_openingLength))}…';
}

typedef PassageKey = (String, String, String);

class NoteFacts {
  NoteFacts(this.note);
  final Json note;
  String get id => note['id'] as String;
  String get title => note['title'] as String? ?? '';
  String get book => note['bookTitle'] as String? ?? '';
  String get source => note['bookId'] as String? ?? 'title:$book';
  String get body => note['body'] as String? ?? '';
  String get quote => note['quote'] as String? ?? '';
  String get author => (note['author'] as String? ?? '').trim();
  int get time => note['createdAt'] as int? ?? 0;
  bool get unplaced => note['placement'] == 'review';
  bool get elsewhere => anchoredElsewhere(note);
  String? get chapterTitle =>
      elsewhere ? null : (note['chapterTitle'] as String?)?.trim();
  static final _file = RegExp(
    r'\.(?:x?html?|xml|md)(?:[#?]|$)',
    caseSensitive: false,
  );
  String get location => _said.isEmpty ? chapterTitle ?? '' : _said;
  String get _said {
    final raw = note['chapter']?.toString().trim() ?? '';
    if (elsewhere || raw.contains('/') || _file.hasMatch(raw)) return '';
    return raw;
  }

  late final tags = noteTags(body);
  late final entry = StudyEntry.parse(body);
  late final prose = readingCopy(body).replaceFirst(_openEnd, '');
  late final brief = _brief();
  String _brief() {
    final words = withoutGaps(readingCopy(noteText(headline)));
    return body.contains(headline) ? previewed(words) : words;
  }

  bool get titled => note['kind'] == 'study' && title.isNotEmpty;
  late final name = titled ? title : _opening(brief.trim().split('\n').first);
  late final category = _category();
  NoteCategory _category() {
    if (note['kind'] == 'highlight') return NoteCategory.highlight;
    if (entry.format == EntryFormat.flashcard ||
        prose.endsWith('?') ||
        note['kind'] == 'study' && title.trimRight().endsWith('?')) {
      return NoteCategory.question;
    }
    if (note['kind'] == 'study' &&
        RegExp(r'''^["“‘'>]''').hasMatch(body.trimLeft())) {
      return NoteCategory.quote;
    }
    return NoteCategory.note;
  }

  String get headline {
    if (entry.format != EntryFormat.note) return readingCopy(entry.front);
    if (category == NoteCategory.question && title.trimRight().endsWith('?')) {
      return title;
    }
    return prose.isNotEmpty
        ? prose
        : quote.trim().isNotEmpty
        ? quote
        : title;
  }

  late final _search = [
    title,
    body,
    book,
    location,
    quote,
  ].join(' ').toLowerCase();
  bool matches(Iterable<String> terms) => terms.every(
    (term) => term.startsWith('#') && term.length > 1
        ? tags.contains(term.substring(1))
        : _search.contains(term),
  );
  late final chapter =
      int.tryParse(_digits.firstMatch(_said)?[0] ?? '') ?? 0x7fffffff;
  late final offset =
      int.tryParse(
        (note['href'] as String? ?? '').split('#').last,
        radix: 10,
      ) ??
      0x7fffffff;
  PassageKey? get passage => !elsewhere && placedPassage(note)
      ? (source, note['href'] as String, quote)
      : null;
  late final topics = _words
      .allMatches(
        '${body.replaceFirst(RegExp(r'\n\n#(recap|explanation|flashcard|reflection)$'), '')} $quote'
            .toLowerCase(),
      )
      .map((m) => m[0]!)
      .whereNot(_skip.contains)
      .toSet();
}

typedef Connection = ({Json note, String reason});

class NoteCatalog {
  NoteCatalog(Iterable<Json> notes)
    : entries = [for (final n in notes) NoteFacts(n)];
  final List<NoteFacts> entries;
  late final byId = {for (final entry in entries) entry.id: entry};
  late final sources = groupBy(entries, (n) => n.source);
  late final _passes = groupBy(
    entries.where((n) => n.passage != null),
    (n) => n.passage!,
  );
  late final _frequency = _counts((n) => n.topics);
  late final tags = _counts((n) => n.tags).entries
      .sorted((a, b) => b.value.compareTo(a.value))
      .map((kv) => kv.key)
      .toList();
  Map<String, int> _counts(Set<String> Function(NoteFacts) read) {
    final counts = <String, int>{};
    for (final n in entries) {
      for (final word in read(n)) {
        counts[word] = (counts[word] ?? 0) + 1;
      }
    }
    return counts;
  }

  List<NoteFacts> filter(
    String query, {
    String? source,
    NoteOrder order = NoteOrder.recent,
  }) {
    final parts = query
        .toLowerCase()
        .split(RegExp(r'\s+'))
        .where((t) => t.isNotEmpty);
    final found = entries
        .where(
          (v) => (source == null || v.source == source) && v.matches(parts),
        )
        .toList();
    mergeSort(
      found,
      compare: (a, b) {
        if (order == NoteOrder.recent) return b.time.compareTo(a.time);
        final byBook = a.book.toLowerCase().compareTo(b.book.toLowerCase());
        if (byBook != 0 || order == NoteOrder.book) return byBook;
        final byChapter = a.chapter.compareTo(b.chapter);
        return byChapter != 0 ? byChapter : a.offset.compareTo(b.offset);
      },
    );
    return found;
  }

  List<NoteFacts> onPassage(NoteFacts note) {
    final other = (_passes[note.passage] ?? const <NoteFacts>[])
        .where(
          (n) =>
              n.id != note.id &&
              (note.entry.suffix.isNotEmpty || n.entry.suffix.isNotEmpty),
        )
        .toList();
    mergeSort(other, compare: (a, b) => b.time.compareTo(a.time));
    return other;
  }

  List<Connection> related(NoteFacts note) {
    final exact = onPassage(note).map((n) => n.id).toSet();
    final ranked = <({double score, Connection link})>[];
    for (final n in entries) {
      if (n.id == note.id || exact.contains(n.id)) continue;
      final tag = note.tags.firstWhereOrNull(
        (v) => !_markers.contains(v) && n.tags.contains(v),
      );
      final shared = note.topics.intersection(n.topics).toList();
      if (tag == null && (shared.isEmpty || note.source != n.source)) continue;
      mergeSort(
        shared,
        compare: (a, b) => _frequency[a]!.compareTo(_frequency[b]!),
      );
      final score =
          (tag == null ? 0.0 : 5.0) +
          shared.fold<double>(
            0,
            (total, word) => total + 1 / _frequency[word]!,
          );
      ranked.add((
        score: score,
        link: (
          note: n.note,
          reason: tag != null ? '#$tag' : shared.take(2).join(' · '),
        ),
      ));
    }
    mergeSort(ranked, compare: (a, b) => b.score.compareTo(a.score));
    return ranked.take(3).map((item) => item.link).toList();
  }
}
