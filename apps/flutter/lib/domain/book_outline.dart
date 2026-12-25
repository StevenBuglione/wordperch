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

typedef ChapterSpan = ({int start, int end, bool begins, bool ends});

ChapterSpan chapterSpan(
  List<OutlineEntry> entries,
  int section,
  int offset,
  int length,
) {
  final at = outlineAt(entries, section, offset);
  final from = at < 0 ? null : entries[at];
  OutlineEntry? next;
  for (final entry in entries) {
    if (!_after(entry, section, offset)) continue;
    if (next == null || _after(next, entry.section, entry.offset)) next = entry;
  }
  final begins = from == null ? section == 0 : from.section == section;
  final inside = next?.section == section;
  return (
    start: from != null && begins ? from.offset.clamp(0, length) : 0,
    end: inside ? next!.offset.clamp(0, length) : length,
    begins: begins,
    ends:
        inside ||
        next == null ||
        next.section == section + 1 && next.offset == 0,
  );
}

int _numberIn(RegExpMatch found, int digits) => switch (found[digits]) {
  final said? => int.tryParse(said) ?? 0,
  null => _roman(found[digits + 1]!),
};

int? itsNumber(String name) {
  final said = name.trim();
  if (_bare.firstMatch(said) ?? _led.firstMatch(said) case final found?) {
    return _numberIn(found, 1);
  }
  final found = _trailed.firstMatch(said);
  return found == null ? null : _numberIn(found, 2);
}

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
