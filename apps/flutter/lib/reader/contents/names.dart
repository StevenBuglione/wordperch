import '../../data/api.dart' show Json;
import '../../data/notes.dart';
import '../../domain/book_outline.dart';
import '../book_parts.dart';
import '../i18n/language.dart';
import '../reading_session.dart';

class BookNames {
  const BookNames(this.r, this.words);
  final ReadingSession r;
  final ReaderStrings words;

  int section(String href) => r.edition.chapters.indexOf(href);

  int inBookOrder(Annotation a, Annotation b) {
    final by = section(a.href).compareTo(section(b.href));
    return by == 0 ? a.start.compareTo(b.start) : by;
  }

  Json? facts(int section) => r.sections
      .where((part) => part['href'] == r.edition.chapters[section])
      .firstOrNull;

  String title(int section) {
    final raw = facts(section)?['title'];
    return raw is String && raw.trim().isNotEmpty
        ? raw.trim()
        : _untitled(section);
  }

  String _untitled(int section) {
    final at = r.sections.indexWhere(
      (part) => part['href'] == r.edition.chapters[section],
    );
    return at < 0
        ? words.readerPagePlace(section + 1, r.edition.chapters.length)
        : BookParts.named(words, r.sections)[at];
  }

  String excerpt(String excerpt, String title) {
    final lines = excerpt.trim().split(RegExp(r'\s*\n\s*'));
    final titled =
        lines.length > 1 && lines.first.toLowerCase() == title.toLowerCase();
    return lines.skip(titled ? 1 : 0).join(' ');
  }

  String? page(int section, int offset) =>
      section < 0 ? null : r.numbered.pageOf(section, offset)?.toString();

  String? pageOf(OutlineEntry row) => row.offset == 0
      ? r.numbered.numbers?.firstOf(row.section).toString()
      : page(row.section, row.offset);

  String? minutes(List<OutlineEntry> rows, OutlineEntry row) {
    if (r.numbered.numbers != null || r.listening) return null;
    if (rows.where((other) => other.section == row.section).length > 1) {
      return null;
    }
    final time = r.look.pace.section(facts(row.section));
    return time == null ? null : words.libraryMinutesShort(time);
  }

  List<OutlineEntry> get outline {
    final named = outlineOf(r.contents, r.edition.chapters);
    if (named.isNotEmpty) return named;
    return [
      for (var i = 0; i < r.edition.chapters.length; i++)
        (
          title: title(i),
          depth: outlineDepth(facts(i)?['depth']),
          section: i,
          offset: 0,
        ),
    ];
  }

  String chapterAt(int section, int offset) {
    if (section < 0) return words.clientEarlierEdition;
    final rows = outline, at = outlineAt(rows, section, offset);
    return at < 0 ? title(section) : rows[at].title;
  }
}
