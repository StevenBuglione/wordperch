import '../data/api.dart';
import '../domain/book_outline.dart';
import 'chapter_name.dart';
import 'i18n/language.dart';

typedef BookPart = ({String name, String href, int from, int? to});

class BookParts {
  BookParts(this.sections, List<Json> contents)
    : _outline = outlineOf(contents, _files(sections));
  BookParts.of(Json details)
    : this(
        (details['sections'] as List? ?? []).cast<Json>(),
        (details['contents'] as List? ?? []).cast<Json>(),
      );
  final List<Json> sections;
  final List<OutlineEntry> _outline;
  static const _heading = 20;

  static List<String> _files(List<Json> sections) => [
    for (final section in sections) section['href'] as String,
  ];

  static String? _own(ReaderStrings words, Json section) => namedChapter(
    words,
    saidNumber(section['chapter'] as int?, section['title'] as String?),
    section['title'] as String?,
  );

  static List<String> named(ReaderStrings words, List<Json> sections) {
    final counted = sections.any((section) => section['chapter'] is int);
    final parts = BookParts(sections, const []);
    return [
      for (final (i, row) in parts.rows(words, _files(sections)).indexed)
        counted || _own(words, sections[i]) != null
            ? row.name
            : words.libraryChapter(i + 1),
    ];
  }

  List<OutlineEntry> _inside(int section) {
    final starts = <int, OutlineEntry>{
      for (final entry in _outline)
        if (entry.section == section) entry.offset: entry,
    };
    return [for (final at in starts.keys.toList()..sort()) starts[at]!];
  }

  List<BookPart> rows(ReaderStrings words, List<String> files) {
    final known = _files(sections);
    String? last;
    final rows = <BookPart>[];
    void add(String? name, String href, int from, [int? to]) {
      rows.add((
        name:
            name ??
            (last == null
                ? words.readerOpeningPages
                : words.readerChapterContinued(last)),
        href: href,
        from: from,
        to: to,
      ));
      last = name ?? last;
    }

    for (final href in files) {
      final at = known.indexOf(href);
      final inside = at < 0 ? const <OutlineEntry>[] : _inside(at);
      if (inside.length < 2 && (inside.firstOrNull?.offset ?? 0) < _heading) {
        final only = inside.firstOrNull?.title;
        add(
          at < 0
              ? null
              : only == null
              ? _own(words, sections[at])
              : namedChapter(words, null, only),
          href,
          0,
        );
        continue;
      }
      if (inside.first.offset >= _heading) {
        add(null, href, 0, inside.first.offset);
      }
      for (final (i, entry) in inside.indexed) {
        add(
          entry.title,
          href,
          entry.offset < _heading ? 0 : entry.offset,
          inside.elementAtOrNull(i + 1)?.offset,
        );
      }
    }
    return rows;
  }

  String _printed(ReaderStrings words, int number, Json? note) {
    final file = sections.indexWhere((s) => s['href'] == note?['href']);
    final place = file < 0
        ? -1
        : outlineAt(_outline, file, note?['start'] as int? ?? 0);
    if (place >= 0 && numberSaidBy(_outline[place]) == number) {
      return _outline[place].title;
    }
    final named = _outline.where((entry) => numberSaidBy(entry) == number);
    return named.length == 1
        ? named.single.title
        : words.libraryChapter(number);
  }

  String chapter(ReaderStrings words, int number, [Json? note]) {
    if (chaptersShareFiles(_outline) &&
        _outline.any((entry) => numberSaidBy(entry) != null)) {
      return _printed(words, number, note);
    }
    final at = sections.indexWhere((s) => s['chapter'] == number);
    if (at < 0) return words.libraryChapter(number);
    final section = sections[at];
    if (note != null && note['href'] == section['href']) {
      final place = outlineAt(_outline, at, note['start'] as int? ?? 0);
      if (place >= 0 && _inside(at).length > 1) return _outline[place].title;
    }
    return _own(words, section)!;
  }
}
