import 'dart:math' as math;

import 'book_outline.dart';

typedef BookPoint = ({int section, int offset});
typedef ReadingAmount = ({int words, int minutes, int letters});

class PrintedChapter {
  const PrintedChapter({
    required this.title,
    required this.number,
    required this.from,
    required this.to,
  });
  final String title;
  final int? number;
  final BookPoint from, to;

  bool holds(BookPoint point) => !_before(point, from) && _before(point, to);
}

class PrintedChapters {
  const PrintedChapters._(this._spans, this.all, this._hrefs, this._files);

  static PrintedChapters? of({
    required List<Map<String, dynamic>> contents,
    required List<Map<String, dynamic>> sections,
    required List<String> files,
    List<Map<String, dynamic>>? told,
  }) {
    final starts = told == null
        ? _worked(outlineOf(contents, files))
        : _shared(toldChapters(told, files));
    if (starts.isEmpty) return null;
    final end = (section: files.length, offset: 0);
    final spans = [
      if (_before(_beginning, starts.first.at))
        PrintedChapter(
          title: '',
          number: null,
          from: _beginning,
          to: starts.first.at,
        ),
      for (final (i, start) in starts.indexed)
        PrintedChapter(
          title: start.title,
          number: start.number,
          from: start.at,
          to: i + 1 < starts.length ? starts[i + 1].at : end,
        ),
    ];
    final listed = {
      for (final start in starts)
        if (start.listed) start.at,
    };
    final known = {for (final facts in sections) facts['href']: facts};
    return PrintedChapters._(
      spans,
      [
        for (final span in spans)
          if (span.title.isNotEmpty && listed.contains(span.from)) span,
      ],
      files,
      [for (final href in files) known[href]],
    );
  }

  final List<PrintedChapter> _spans, all;
  final List<String> _hrefs;
  final List<Map<String, dynamic>?> _files;

  BookPoint get end => (section: _files.length, offset: 0);

  int fileOf(String href) => _hrefs.indexOf(href);

  PrintedChapter? holding(String href, int offset) => switch (fileOf(href)) {
    < 0 => null,
    final section => at(section, offset),
  };

  ({ReadingAmount chapter, ReadingAmount after})? leftFrom(
    String href,
    int offset,
  ) {
    final chapter = holding(href, offset);
    if (chapter == null) return null;
    final here = (section: fileOf(href), offset: offset);
    return (
      chapter: between(here, chapter.to),
      after: between(chapter.to, end),
    );
  }

  String placeOf(PrintedChapter chapter) => switch (chapter.from) {
    (:final section, offset: 0) => _hrefs[section],
    (:final section, :final offset) => '${_hrefs[section]}#$offset',
  };

  PrintedChapter? at(int section, int offset) {
    final point = (section: section, offset: offset);
    return _spans.where((span) => span.holds(point)).firstOrNull;
  }

  bool runsInto(int section) => switch (at(section, 0)) {
    PrintedChapter(:final from) => _before(from, (section: section, offset: 0)),
    null => false,
  };

  ReadingAmount between(BookPoint from, BookPoint to) {
    var words = 0.0, minutes = 0.0, letters = 0;
    final last = math.min(to.section, _files.length - 1);
    for (var i = from.section; i <= last; i++) {
      final facts = _files[i];
      final length = facts?['length'] as int? ?? 0;
      final start = i == from.section ? from.offset : 0;
      final stop = i == to.section ? math.min(to.offset, length) : length;
      if (length < 1 || stop <= start) continue;
      final share = (stop - start) / length;
      words += (facts?['words'] as int? ?? 0) * share;
      minutes += (facts?['minutes'] as int? ?? 0) * share;
      letters += stop - start;
    }
    return (words: words.ceil(), minutes: minutes.ceil(), letters: letters);
  }

  List<OutlineEntry> ordered(List<OutlineEntry> outline) => [
    for (final entry in outline)
      (
        title: entry.title,
        depth: entry.depth,
        section: all.where((one) => _before(one.from, _pointOf(entry))).length,
        offset: 0,
      ),
  ];

  int named(String title, int section) => all.lastIndexWhere(
    (one) => one.title == title && one.from.section <= section,
  );

  double shareRead(PrintedChapter chapter, BookPoint here) {
    final whole = between(chapter.from, chapter.to).letters;
    if (whole < 1 || _before(here, chapter.from)) return 0;
    return (between(chapter.from, here).letters / whole).clamp(0, 1);
  }

  BookPoint pointAt(double share) {
    var left = (between(_beginning, end).letters * share).round();
    for (final (section, facts) in _files.indexed) {
      final length = facts?['length'] as int? ?? 0;
      if (left < length) return (section: section, offset: left);
      left -= length;
    }
    return end;
  }

  bool finished(PrintedChapter chapter) {
    final last = chapter.to.offset > 0
        ? chapter.to.section
        : chapter.to.section - 1;
    for (var i = chapter.from.section; i <= last; i++) {
      if (_files[i]?['completed'] != true) return false;
    }
    return true;
  }
}

const _beginning = (section: 0, offset: 0);

final _besideNumbers = RegExp(
  r'^(?:prologue|epilogue|interlude|pr[oó]logo|ep[ií]logo|interludio)\b',
  caseSensitive: false,
);

BookPoint _pointOf(OutlineEntry entry) =>
    (section: entry.section, offset: entry.offset);

bool _before(BookPoint one, BookPoint other) =>
    one.section < other.section ||
    one.section == other.section && one.offset < other.offset;

typedef ToldChapter = ({BookPoint at, String title, int? number, bool listed});

List<ToldChapter> _shared(List<ToldChapter> told) {
  final seen = <int>{};
  return told.any((one) => one.listed && !seen.add(one.at.section)) ? told : [];
}

int? toldNumber(List<ToldChapter> told, BookPoint here) =>
    told.where((one) => !_before(here, one.at)).lastOrNull?.number;

List<ToldChapter> toldChapters(
  List<Map<String, dynamic>> rows,
  List<String> files,
) {
  final sections = {for (final (i, href) in files.indexed) href: i};
  return [
    for (final row in rows)
      if (sections[row['href']] case final section?)
        (
          at: (section: section, offset: row['offset'] as int),
          title: (row['title'] as String).trim(),
          number: row['number'] as int?,
          listed: row['listed'] as bool,
        ),
  ];
}

List<ToldChapter> _worked(List<OutlineEntry> outline) {
  if (!chaptersShareFiles(outline)) return [];
  final starts = _starts(outline);
  final numbered = starts.any((entry) => numberSaidBy(entry) != null);
  return [
    for (final entry in starts)
      (
        at: _pointOf(entry),
        title: entry.title,
        number: numberSaidBy(entry),
        listed:
            !numbered ||
            numberSaidBy(entry) != null ||
            _besideNumbers.hasMatch(entry.title),
      ),
  ];
}

List<OutlineEntry> _starts(List<OutlineEntry> outline) {
  final starts = <BookPoint, OutlineEntry>{};
  for (final entry in outline) {
    if (!namesAChapter(entry)) continue;
    final point = _pointOf(entry), kept = starts[point];
    if (kept == null || numberSaidBy(kept) == null) starts[point] = entry;
  }
  final points = starts.keys.toList()
    ..sort((a, b) => _before(a, b) ? -1 : (_before(b, a) ? 1 : 0));
  return [for (final point in points) starts[point]!];
}
