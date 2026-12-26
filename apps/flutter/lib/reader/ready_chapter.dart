import '../data/api.dart';
import '../data/catalog.dart';
import '../data/edition.dart';
import '../data/offline/downloads.dart';
import '../data/reading_settings.dart';
import '../domain/printed_chapters.dart';
import '../domain/text_anchor.dart';
import 'chapter_style.dart';
import 'page_layout.dart';

class ReadyChapter {
  ReadyChapter({
    required this.bookId,
    required this.edition,
    required this.href,
    required this.offset,
    required this.source,
    required this.look,
    required this.sections,
    this.printed,
    this.markup,
    this.family,
    PageLayoutCache? pages,
  }) : pages = pages ?? PageLayoutCache();

  final PageLayoutCache pages;

  final String bookId, href, source;
  final int offset;
  final Edition edition;
  final ReadingSettings look;
  final List<Json> sections;
  final PrintedChapters? printed;
  final ChapterStyle? markup;
  final String? family;

  bool matches(String book, Edition current, String anchor) =>
      bookId == book &&
      href == anchor &&
      edition.id == current.id &&
      edition.manifest != null &&
      current.manifest != null &&
      edition.manifest!['sourceSha256'] == current.manifest!['sourceSha256'] &&
      edition.manifest!['textVersion'] == current.manifest!['textVersion'] &&
      _sameBlocks(current);

  bool _sameBlocks(Edition current) {
    final before = edition.blocks(href), now = current.blocks(href);
    if (before.length != now.length) return false;
    for (var i = 0; i < before.length; i++) {
      if (before[i] != now[i]) return false;
    }
    return true;
  }

  static Future<ReadyChapter?> local(
    Downloads downloads,
    CatalogBook book,
    ReadingSettings look,
  ) async {
    if (!downloads.allowed ||
        book.loan != null ||
        look.way == ReadingWay.listen) {
      return null;
    }
    try {
      final copy = await downloads.cached(book.id);
      final place = copy?.place;
      if (copy == null || place == null) return null;
      final files = Editions(downloads.api, saved: copy);
      final edition = await files.prepare(book.id);
      if (!edition.chapters.contains(place.href) ||
          edition.layout == 'comic' ||
          edition.layout == 'pdf-scan' ||
          edition.layout == 'pdf' && look.original) {
        return null;
      }
      final source = await files.chapter(edition, place.href);
      if (source.isEmpty || !validOffsets(source, place.offset, place.offset)) {
        return null;
      }
      final details = copy.data['detail'] as Json?;
      final sections = (details?['sections'] as List? ?? []).cast<Json>();
      return ReadyChapter(
        bookId: book.id,
        edition: edition,
        href: place.href,
        offset: place.offset,
        source: source,
        look: look,
        sections: sections,
        printed: PrintedChapters.of(
          contents: (details?['contents'] as List? ?? []).cast<Json>(),
          sections: sections,
          files: edition.chapters,
          told: (details?['printedChapters'] as List?)?.cast<Json>(),
        ),
        markup: ChapterStyle(source, copy.marks(place.href), href: place.href),
      );
    } on Object {
      return null;
    }
  }
}
