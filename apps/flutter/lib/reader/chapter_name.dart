import '../domain/book_outline.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

({int? number, String name}) _chapter(ReadingSession r) {
  final chapters = r.edition.chapters;
  final rows = outlineOf(r.contents, chapters);
  final at = outlineAt(rows, r.section, r.offset);
  final section = at < 0 ? r.section : rows[at].section;
  final facts = r.sections
      .where((part) => part['href'] == chapters[section])
      .firstOrNull;
  final said = facts?['title'];
  final name = at < 0 ? (said is String ? said.trim() : '') : rows[at].title;
  final number = facts == null ? section + 1 : facts['chapter'] as int?;
  return (number: number, name: name);
}

int? chapterNumber(ReadingSession r) => _chapter(r).number;

String? chapterShort(ReaderStrings words, ReadingSession r) =>
    switch (_chapter(r)) {
      (:final int number, name: _) => words.libraryChapter(number),
      (number: null, :final name) => name.isEmpty ? null : name,
    };

String? chapterLine(ReaderStrings words, ReadingSession r) {
  final (:number, :name) = _chapter(r);
  if (number != null && (name.isEmpty || onlyItsNumber(name, number))) {
    return words.libraryChapter(number);
  }
  if (name.isEmpty) return null;
  return number == null || saysItsNumber(name, number)
      ? name
      : words.readerChapterNamed(number, name);
}
