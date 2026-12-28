import 'quotation.dart';

typedef OutlineEntry = ({String title, int depth, int section, int offset});

List<OutlineEntry> outlineOf(
  List<Map<String, dynamic>> contents,
  List<String> chapters,
) {
  final sections = {for (final (i, href) in chapters.indexed) href: i};
  return [
    for (final entry in contents)
      if ((sections[entry['href']], entry['title']) case (
        final section?,
        final String title,
      ) when title.trim().isNotEmpty)
        (
          title: title.trim(),
          depth: outlineDepth(entry['depth']),
          section: section,
          offset: switch (entry['offset']) {
            final int offset when offset > 0 => offset,
            _ => 0,
          },
        ),
  ];
}

int outlineDepth(Object? depth) => depth is int ? depth.clamp(0, 3) : 0;

int outlineAt(List<OutlineEntry> entries, int section, int offset) {
  var found = -1;
  for (final (i, entry) in entries.indexed) {
    if (_after(entry, section, offset)) continue;
    if (found < 0 || !_after(entries[found], entry.section, entry.offset)) {
      found = i;
    }
  }
  return found;
}

int _numberIn(RegExpMatch found, int digits) => switch (found[digits]) {
  final said? => int.tryParse(said) ?? 0,
  null => _roman(found[digits + 1]!),
};

bool _after(OutlineEntry entry, int section, int offset) =>
    entry.section > section ||
    entry.section == section && entry.offset > offset;

final _numbered = RegExp(
  r'^(chapter|cap[ií]tulo|part|parte|book|libro)\b|^(\d+|[ivxlc]+)\s*[.:)–—-]',
  caseSensitive: false,
);

bool saysItsNumber(String name, int number) =>
    _numbered.hasMatch(name) || RegExp('\\b$number\\b').hasMatch(name);

final _bare = RegExp(
  r'^(?:(?:chapter|cap[ií]tulo)\s+)?(?:(\d+)|([ivxlc]+))\s*[.:]?$',
  caseSensitive: false,
);

const _numerals = {'i': 1, 'v': 5, 'x': 10, 'l': 50, 'c': 100};

int _roman(String numeral) {
  final values = [
    for (final letter in numeral.toLowerCase().split('')) _numerals[letter]!,
  ];
  var sum = 0;
  for (final (i, value) in values.indexed) {
    final less = i + 1 < values.length && value < values[i + 1];
    sum += less ? -value : value;
  }
  return sum;
}

final _led = RegExp(
  r'^(?:(?:chapter|cap[ií]tulo)\s+)?(?:(\d+)|([ivxlc]+))\s*[.:—–-]\s*(\S.*)$',
  caseSensitive: false,
);

final _trailed = RegExp(
  r'^(\S.*?)\s+(?:chapter|cap[ií]tulo)\s+(?:(\d+)|([ivxlc]+))\s*[.:]?$',
  caseSensitive: false,
);

String withoutItsNumber(String name, int number) {
  final said = name.trim();
  if (_led.firstMatch(said) case final found?) {
    return _numberIn(found, 1) == number ? found[3]! : name;
  }
  final found = _trailed.firstMatch(said);
  return found != null && _numberIn(found, 2) == number ? found[1]! : name;
}

bool onlyItsNumber(String name, int number) {
  final found = _bare.firstMatch(name.trim());
  return found != null && _numberIn(found, 1) == number;
}

const _label = r'(?:chapter|cap[ií]tulo)\s*(?:(\d{1,3})|([ivxlc]+))';

final _opening = RegExp('^$_label\\b', caseSensitive: false);

final _afterCaption = RegExp(
  '\\b$_label\\s*(?:[.:)–—-]|\$)',
  caseSensitive: false,
);

final _separators = RegExp(r'^[\s.:)–—-]+');

final _readable = RegExp(r'[\p{L}\p{N}]', unicode: true);

typedef ChapterHeading = ({int number, String name, bool captioned});

ChapterHeading? chapterHeading(String title) {
  for (final rule in [_opening, _afterCaption]) {
    final found = rule.firstMatch(title);
    final number = _numberOf(found, spoken: true);
    if (found == null || number == null) continue;
    final rest = title.substring(found.end).replaceFirst(_separators, '');
    return (
      number: number,
      name: _readable.hasMatch(rest) ? rest.trim() : '',
      captioned: found.start > 0,
    );
  }
  return null;
}

final _leading = RegExp(
  r'^(?:(\d{1,3})|([ivxlc]+))\s*(?:[.:)–—-]\s*\S|[.:]?$)',
  caseSensitive: false,
);

final _wellFormed = RegExp(
  r'^c{0,3}(?:xc|xl|l?x{0,3})(?:ix|iv|v?i{0,3})$',
  caseSensitive: false,
);

int? _numberOf(RegExpMatch? found, {required bool spoken}) {
  if (found == null) return null;
  if (found[1] case final digits?) return int.parse(digits);
  final numeral = found[2]!;
  final initial = numeral.length == 1 && 'cl'.contains(numeral.toLowerCase());
  if (!_wellFormed.hasMatch(numeral) || initial && !spoken) return null;
  return _roman(numeral);
}

final _numberFirst = RegExp(
  r'^(?:\d{1,3}|[ivxlc]+)\s*[.:)–—-]\s*(?=\S)',
  caseSensitive: false,
);

String nameWithoutNumber(String title, int number) {
  final name = title.trim();
  if (chapterHeading(name) case (
    number: final said,
    :final name,
    captioned: _,
  ) when said == number) {
    return name;
  }
  if (onlyItsNumber(name, number)) return '';
  return _numberOf(_leading.firstMatch(name), spoken: false) == number
      ? name.replaceFirst(_numberFirst, '')
      : name;
}

int? numberSaidBy(OutlineEntry entry) =>
    chapterHeading(entry.title)?.number ??
    (entry.depth > 0
        ? null
        : _numberOf(_leading.firstMatch(entry.title), spoken: false));

int? saidNumber(String? title) =>
    numberSaidBy((title: title?.trim() ?? '', depth: 0, section: 0, offset: 0));

String? firstWordsOf(Map<String, dynamic>? section, String language) =>
    switch (section?['opening']) {
      final String words when words.trim().isNotEmpty => quotedIn(
        language,
        words
            .trim()
            .replaceAll(RegExp('[“«]'), '‘')
            .replaceAll(RegExp('[”»]'), '’')
            .replaceAll('"', "'"),
      ),
      _ => null,
    };

final _division = RegExp(
  r'^(?:part|parte|book|libro|volume|volumen)\b',
  caseSensitive: false,
);

bool namesADivision(OutlineEntry entry) => _division.hasMatch(entry.title);

bool namesAChapter(OutlineEntry entry) =>
    (entry.depth == 0 || chapterHeading(entry.title) != null) &&
    !namesADivision(entry);

bool chaptersShareFiles(List<OutlineEntry> entries) {
  final seen = <int>{};
  return entries.where(namesAChapter).any((entry) => !seen.add(entry.section));
}
