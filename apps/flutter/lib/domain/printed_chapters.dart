import 'dart:math' as math;

import 'book_outline.dart';

typedef BookPoint = ({int section, int offset});
typedef ReadingAmount = ({int words, int minutes, int letters});

class PrintedChapter {
  const PrintedChapter({
    required this.title,
    required this.number,
    required this.from,
    required this.heading,
    required this.to,
  });
  final String title;
  final int? number;
  final BookPoint from, heading, to;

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
    final outline = outlineOf(contents, files);
    final starts = told == null
        ? _worked(outline)
        : _placed(toldChapters(told, files), outline);
    final known = {for (final facts in sections) facts['href']: facts};
    final facts = [for (final href in files) known[href]];
    final share = told == null
        ? chaptersShareFiles(outline)
        : _shareFiles(starts);
    final numbered = starts.where((one) => one.listed && one.number != null);
    final sure = numbered.length > 1 && !_aNumberIsMissing(starts, facts);
    if (!share && !sure) return null;
    final end = (section: files.length, offset: 0);
    final spans = [
      if (_before(_beginning, starts.first.from))
        PrintedChapter(
          title: '',
          number: null,
          from: _beginning,
          heading: _beginning,
          to: starts.first.from,
        ),
      for (final (i, start) in starts.indexed)
        PrintedChapter(
          title: start.title,
          number: start.number,
          from: start.from,
          heading: start.heading,
          to: i + 1 < starts.length ? starts[i + 1].from : end,
        ),
    ];
    final listed = {
      for (final start in starts)
        if (start.listed) start.from,
    };
    return PrintedChapters._(
      spans,
      [
        for (final span in spans)
          if (span.title.isNotEmpty && listed.contains(span.from)) span,
      ],
      files,
      facts,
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

  String placeOf(PrintedChapter chapter) => switch (chapter.heading) {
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
        section: all
            .where((one) => _before(one.heading, _pointOf(entry)))
            .length,
        offset: 0,
      ),
  ];

  int named(String title, int section) => all.lastIndexWhere(
    (one) => one.title == title && one.heading.section <= section,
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

List<BookPoint> _openings(
  List<OutlineEntry> outline,
  List<OutlineEntry> starts,
) {
  final divisions = [
    for (final entry in outline)
      if (namesADivision(entry)) _pointOf(entry),
  ];
  return [
    for (final (i, start) in starts.indexed)
      divisions
          .where((one) => i == 0 || _before(_pointOf(starts[i - 1]), one))
          .fold(_pointOf(start), (at, one) => _before(one, at) ? one : at),
  ];
}

typedef _Start = ({
  BookPoint from,
  BookPoint heading,
  String title,
  int? number,
  bool listed,
});

bool _shareFiles(List<_Start> starts) {
  final seen = <int>{};
  return starts.any((one) => one.listed && !seen.add(one.from.section));
}

bool _aNumberIsMissing(List<_Start> starts, List<Map<String, dynamic>?> files) {
  for (final (i, start) in starts.indexed) {
    final later = starts.skip(i + 1);
    final number = start.listed ? start.number : null;
    final next = later.where((one) => one.listed).firstOrNull?.number;
    if (number == null || next == null || next == number + 1) continue;
    final to = later.first.from;
    final last = to.offset > 0 ? to.section : to.section - 1;
    for (var at = start.heading.section + 1; at <= last; at++) {
      if ((files[at]?['length'] as int? ?? 0) > 0) return true;
    }
  }
  return false;
}

typedef ToldChapter = ({BookPoint at, String title, int? number, bool listed});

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

List<_Start> _placed(List<ToldChapter> told, List<OutlineEntry> outline) => [
  for (final (i, one) in told.indexed)
    (
      from: one.at,
      heading: outline
          .where((entry) => entry.title.trim() == one.title)
          .map(_pointOf)
          .firstWhere(
            (at) =>
                !_before(at, one.at) &&
                (i + 1 == told.length || _before(at, told[i + 1].at)),
            orElse: () => one.at,
          ),
      title: one.title,
      number: one.number,
      listed: one.listed,
    ),
];

List<_Start> _worked(List<OutlineEntry> outline) {
  final starts = _starts(outline), from = _openings(outline, starts);
  final numbered = starts.any((entry) => numberSaidBy(entry) != null);
  return [
    for (final (i, entry) in starts.indexed)
      (
        from: from[i],
        heading: _pointOf(entry),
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
