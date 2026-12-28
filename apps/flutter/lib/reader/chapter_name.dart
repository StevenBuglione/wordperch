import '../data/api.dart' show Json;
import '../domain/book_outline.dart';
import '../domain/study_page.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

String? sectionName(ReaderStrings words, Json? section) {
  final title = section?['title'] as String?;
  return namedChapter(words, saidNumber(title), title) ??
      sectionBeginning(words, section);
}

String? beginningOf(Json? section) =>
    firstWordsOf(section, shownWords.language);

String? sectionBeginning(ReaderStrings words, Json? section) =>
    switch (section?['part']) {
      final int part => words.listenPart(part, section?['parts'] as int),
      _ when section?['picture'] == true => words.libraryPicture,
      _ => beginningOf(section),
    };

String recordedName(ReaderStrings words, String? title, int file, int files) =>
    namedChapter(words, saidNumber(title), title) ??
    words.listenPart(file + 1, files);

({int? number, int? counted, String name, bool picture}) _chapter(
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
      picture: false,
    );
  }
  final chapters = r.edition.chapters;
  final rows = outlineOf(r.contents, chapters);
  final at = outlineAt(rows, here, offset);
  final section = at < 0 ? here : rows[at].section;
  final facts = r.sections
      .where((part) => part['href'] == chapters[section])
      .firstOrNull;
  final own = (facts?['title'] as String?)?.trim() ?? '';
  final nameless = rows.isEmpty && own.isEmpty;
  final name = at >= 0
      ? rows[at].title
      : nameless
      ? beginningOf(facts) ?? ''
      : own;
  final printed = at < 0 ? null : numberSaidBy(rows[at]);
  final counted = facts?['chapter'] as int?;
  final filed = printed ?? (r.printed == null ? counted : null);
  return (
    number: saidNumber(name),
    counted: filed,
    name: name,
    picture: nameless && facts?['picture'] == true,
  );
}

int? chapterNumber(ReadingSession r, [(int section, int offset)? place]) =>
    _chapter(r, place).counted;

int? chapterCounted(ReadingSession r) =>
    r.printed == null ? r.chapter(r.href) : chapterNumber(r);

int? chapterHeard(ReadingSession r, (int section, int offset) place) {
  final (:number, :name, counted: _, picture: _) = _chapter(r, place);
  return chapterHeading(name)?.number ?? number;
}

int? chapterSaid(ReadingSession r) => _chapter(r).number;

String? chapterShort(
  ReaderStrings words,
  ReadingSession r, [
  (int section, int offset)? place,
]) {
  final (:number, :name, counted: _, :picture) = _chapter(r, place);
  return picture ? words.libraryPicture : shortChapter(words, number, name);
}

String? shortChapter(ReaderStrings words, int? number, String? title) {
  final name = title?.trim() ?? '';
  return switch (chapterHeading(name)?.number ?? number) {
    final said? => words.libraryChapter(said),
    null => name.isEmpty ? null : name,
  };
}

String chapterOfPassage(ReaderStrings words, ReadingSession r, Json passage) {
  final section = r.edition.chapters.indexOf(passage['href'] as String);
  final place = (section, passage['start'] as int);
  if (section >= 0) return chapterShort(words, r, place) ?? words.studyPassage;
  final numbered = r.printed?.all.any((one) => one.number != null) ?? true;
  return switch (printedChapter(passage['chapter'], numbered: numbered)) {
    final number? => words.libraryChapter(number),
    null => words.studyPassage,
  };
}

String? chapterOfSource(ReaderStrings words, StudyPage page, Json source) =>
    shortChapter(
      words,
      page.printed(source['chapter']),
      source['chapterTitle'] as String?,
    );

String chapterOfStudy(ReaderStrings words, StudyPage page, int chapter) =>
    shortChapter(
      words,
      page.printed(chapter),
      page.sources
              .where((source) => source['chapter'] == chapter)
              .map((source) => source['chapterTitle'])
              .firstOrNull
          as String?,
    ) ??
    words.studyRecapScopeChapter;

bool countsDown(ReadingSession r) {
  if (r.edition.chapters.length == 1) return true;
  final (:number, :name, counted: _, picture: _) = _chapter(r);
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
  if (place == null) {
    return (number: printed == null ? null : number, name: null);
  }
  final name = chapterTitleOf(r, place), heard = chapterHeard(r, place);
  return heard == null
      ? (number: null, name: name.isEmpty ? null : name)
      : (number: heard, name: null);
}

String? chapterLine(
  ReaderStrings words,
  ReadingSession r, [
  (int section, int offset)? place,
]) {
  final (:number, :name, counted: _, :picture) = _chapter(r, place);
  return picture ? words.libraryPicture : namedChapter(words, number, name);
}

String chapterTitleOf(ReadingSession r, [(int section, int offset)? place]) =>
    _chapter(r, place).name;

String? chapterSpoken(ReaderStrings words, int? number, String? title) =>
    namedChapter(words, number, title) ??
    (number == null ? null : words.liveChapter(number));

extension SpokenPlaces on ReaderStrings {
  String? placeOf(int? number, String? title) =>
      chapterSpoken(this, number, title);
}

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
