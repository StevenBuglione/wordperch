import '../domain/book_outline.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

String? chapterLine(ReaderStrings words, ReadingSession r) {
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
  if (name.isEmpty) return number == null ? null : words.libraryChapter(number);
  return number == null || saysItsNumber(name, number)
      ? name
      : words.readerChapterNamed(number, name);
}
