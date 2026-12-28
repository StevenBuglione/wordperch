import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../data/reading_settings.dart' show ReadingWay;
import '../../domain/book_outline.dart';
import '../../domain/focus_turn.dart';
import '../../domain/reading_pace.dart';
import '../chapter_name.dart';
import '../chapter_reading.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../past_chapter.dart';
import '../reading_session.dart';

List<int> _lengths(ReadingSession r) => [
  for (final href in r.edition.chapters) r.edition.lengthOf(href) ?? 1,
];

bool _looksBack(LibrarySession session, ReadingSession r) =>
    r.pastHere != null && !session.offline && session.reader.canAsk;

bool turnWaits(
  BuildContext context,
  ReadingSession r,
  ReadingWay way, {
  bool stops = false,
}) =>
    stops ||
    way == ReadingWay.focus && r.stretch.finishedChapter() ||
    way != ReadingWay.listen && MediaQuery.accessibleNavigationOf(context);

FocusTurn turnToNext(
  ReaderStrings words,
  LibrarySession session,
  ReadingSession r, {
  required int pace,
  bool waits = false,
}) {
  final to = r.nextChapter, next = r.edition.chapters[to.section];
  final facts = r.sections.where((s) => s['href'] == next).firstOrNull;
  final printed = r.printed, begins = printed?.at(to.section, to.offset);
  final heading = begins?.title, said = chapterHeading(heading ?? '');
  final chapter = switch (begins) {
    null => saidNumber(facts?['title'] as String?),
    final begins => begins.number,
  };
  final named =
      said?.name ?? heading ?? (facts?['title'] as String?)?.trim() ?? '';
  final count = chapter == null ? null : words.libraryChapter(chapter);
  final title = named.isEmpty
      ? count ?? sectionBeginning(words, facts) ?? words.readerChapterNext
      : named;
  return FocusTurn(
    section: to.section,
    lengths: _lengths(r),
    title: title,
    label: title == count ? null : count,
    heading: heading,
    minutes: begins == null
        ? ReadingPace(pace).section(facts)
        : ReadingPace(
            pace,
          ).minutes(printed!.between(begins.from, begins.to).words, null),
    waits: waits,
    canLookBack: _looksBack(session, r),
  );
}

FocusTurn turnToEnd(
  ReaderStrings words,
  LibrarySession session,
  ReadingSession r, {
  required String book,
}) => FocusTurn(
  section: r.section,
  lengths: _lengths(r),
  title: words.focusTurnEnd,
  label: book,
  ending: true,
  canLookBack: _looksBack(session, r),
);

void passTitle(ReadingSession r, FocusTurn turn) {
  final from = r.offset;
  final skip = openingAfterTitle(
    r.text.substring(from),
    turn.heading ?? turn.title,
  );
  if (skip == 0) return;
  unawaited(r.journal.observe(r.href, r.text, from, from + skip));
  r.seek(from + skip);
}
