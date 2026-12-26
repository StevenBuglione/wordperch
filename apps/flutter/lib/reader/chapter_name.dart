import '../domain/book_outline.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

({int? number, String name}) _chapter(
  ReadingSession r, [
  (int section, int offset)? place,
]) {
  final (here, offset) = place ?? (r.section, r.offset);
  final chapters = r.edition.chapters;
  final rows = outlineOf(r.contents, chapters);
  final at = outlineAt(rows, here, offset);
  final section = at < 0 ? here : rows[at].section;
  final facts = r.sections
      .where((part) => part['href'] == chapters[section])
      .firstOrNull;
  final said = facts?['title'];
  final name = at < 0 ? (said is String ? said.trim() : '') : rows[at].title;
  final printed = at < 0 ? null : numberSaidBy(rows[at]);
  final counted = facts == null ? section + 1 : facts['chapter'] as int?;
  final number = printed ?? (chaptersShareFiles(rows) ? null : counted);
  return (number: number, name: name);
}

int? chapterNumber(ReadingSession r, [(int section, int offset)? place]) =>
    _chapter(r, place).number;

bool countsDown(ReadingSession r) {
  if (r.edition.chapters.length == 1) return true;
  final (:number, :name) = _chapter(r);
  return number != null || name.isNotEmpty;
}

String? chapterShort(ReaderStrings words, ReadingSession r) =>
    switch (_chapter(r)) {
      (:final int number, name: _) => words.libraryChapter(number),
      (number: null, :final name) => name.isEmpty ? null : name,
    };

String? chapterLine(
  ReaderStrings words,
  ReadingSession r, [
  (int section, int offset)? place,
]) {
  final (:number, :name) = _chapter(r, place);
  return namedChapter(words, number, name);
}

String chapterTitleOf(ReadingSession r, [(int section, int offset)? place]) =>
    _chapter(r, place).name;

String? namedChapter(ReaderStrings words, int? number, String? title) {
  final name = title?.trim() ?? '';
  final heading = chapterHeading(name);
  if (heading case (:final number, name: '', captioned: _)) {
    return words.libraryChapter(number);
  }
  if (heading case (:final number, :final name, captioned: true)) {
    return words.readerChapterNamed(number, name);
  }
  if (number != null && (name.isEmpty || onlyItsNumber(name, number))) {
    return words.libraryChapter(number);
  }
  if (name.isEmpty) return null;
  return number == null || saysItsNumber(name, number)
      ? name
      : words.readerChapterNamed(number, name);
}
