import '../data/location.dart';
import '../domain/book_outline.dart';
import 'chapter_name.dart';
import 'chapter_reading.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

class PastChapter {
  const PastChapter(this.filed, {this.number, this.title = '', this.at});
  final int filed;
  final int? number;
  final String title;
  final (String href, int offset)? at;

  int? get asked => at == null ? filed : number;

  String name(ReaderStrings words) =>
      shortChapter(words, title.isEmpty ? number : saidNumber(title), title) ??
      words.studyRecapScopeChapter;

  ReaderLocation location(String book, ReaderStrings words) {
    final name = this.name(words);
    return ReaderLocation([
      'debrief',
      book,
      '$filed',
      if (at case (final href, final offset)) ...['$href#$offset', name],
    ], name);
  }

  static PastChapter? linked(List<String> parts) {
    final filed = int.tryParse(parts.elementAtOrNull(2) ?? '');
    if (filed == null || filed <= 0) return null;
    final place = parts.elementAtOrNull(3) ?? '', cut = place.lastIndexOf('#');
    final offset = cut < 1 ? null : int.tryParse(place.substring(cut + 1));
    if (offset == null) return PastChapter(filed);
    return PastChapter(
      filed,
      title: parts.elementAtOrNull(4) ?? '',
      at: (place.substring(0, cut), offset),
    );
  }

  @override
  bool operator ==(Object other) =>
      other is PastChapter && other.filed == filed && other.at == at;

  @override
  int get hashCode => Object.hash(filed, at);
}

extension PastChapters on ReadingSession {
  PastChapter? pastAt(int section, int offset) {
    final href = edition.chapters[section], filed = chapter(href);
    final printed = this.printed?.at(section, offset);
    if (filed == null) return null;
    if (this.printed == null) {
      final place = (section, offset);
      return PastChapter(
        filed,
        number: chapterHeard(this, place),
        title: chapterTitleOf(this, place),
      );
    }
    if (chapters.told == null || printed == null || printed.title.isEmpty) {
      return null;
    }
    return PastChapter(
      filed,
      number: printed.number,
      title: printed.title,
      at: (href, offset),
    );
  }

  PastChapter? get pastHere => pastAt(section, reachedAt);
  PastChapter? get pastFile =>
      chapterGoesOn ? null : pastAt(section, text.length);
}
