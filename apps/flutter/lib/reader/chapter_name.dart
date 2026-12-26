import '../domain/book_outline.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

({int? number, int? counted, String name}) _chapter(
  ReadingSession r, [
  (int section, int offset)? place,
]) {
  final (here, offset) = place ?? (r.section, r.offset);
  if (r.printed?.at(here, offset) case final printed?
      when printed.title.isNotEmpty) {
    return (
      number: printed.number,
      counted: printed.number,
      name: printed.title,
    );
  }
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
  final counted = facts?['chapter'] as int?;
  final filed = printed ?? (r.printed == null ? counted : null);
  return (number: saidNumber(filed, name), counted: filed, name: name);
}

int? chapterNumber(ReadingSession r, [(int section, int offset)? place]) =>
    _chapter(r, place).counted;

int? chapterSaid(ReadingSession r) => _chapter(r).number;

String? chapterShort(
  ReaderStrings words,
  ReadingSession r, [
  (int section, int offset)? place,
]) {
  final (:number, :name, counted: _) = _chapter(r, place);
  return shortChapter(words, number, name);
}

String? shortChapter(ReaderStrings words, int? number, String? title) {
  final name = title?.trim() ?? '';
  return switch (chapterHeading(name)?.number ?? number) {
    final said? => words.libraryChapter(said),
    null => name.isEmpty ? null : name,
  };
}

bool countsDown(ReadingSession r) {
  if (r.edition.chapters.length == 1) return true;
  final (:number, :name, counted: _) = _chapter(r);
  return number != null || name.isNotEmpty;
}

({int? number, String? name}) chapterCalled(ReadingSession r, int number) {
  final printed = r.printed;
  final place = printed == null
      ? switch (r.edition.chapters.indexWhere(
          (href) => r.chapter(href) == number,
        )) {
          < 0 => null,
          final section => (section, 0),
        }
      : switch (printed.all
            .where((one) => one.number == number)
            .firstOrNull
            ?.from) {
          final from? => (from.section, from.offset),
          null => null,
        };
  if (place == null) return (number: number, name: null);
  final (number: said, :name, counted: _) = _chapter(r, place);
  final heard = chapterHeading(name)?.number ?? said;
  return heard == null && name.isNotEmpty
      ? (number: null, name: name)
      : (number: heard ?? number, name: null);
}

String? chapterLine(
  ReaderStrings words,
  ReadingSession r, [
  (int section, int offset)? place,
]) {
  final (:number, :name, counted: _) = _chapter(r, place);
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
