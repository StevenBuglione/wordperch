import 'dart:async';

import '../../domain/focus_turn.dart';
import '../../domain/reading_pace.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import '../words_ahead.dart';

List<int> _lengths(ReadingSession r) => [
  for (final href in r.edition.chapters) r.edition.lengthOf(href) ?? 1,
];

bool _looksBack(LibrarySession session) =>
    !session.offline && session.reader.canAsk;

FocusTurn turnToNext(
  ReaderStrings words,
  LibrarySession session,
  ReadingSession r, {
  required int pace,
  bool waits = false,
}) {
  final at = r.following ?? r.section + 1, next = r.edition.chapters[at];
  final facts = r.sections.where((s) => s['href'] == next).firstOrNull;
  final chapter = facts?['chapter'] as int?;
  final named = (facts?['title'] as String?)?.trim() ?? '';
  final count = chapter == null ? null : words.libraryChapter(chapter);
  final title = named.isEmpty ? count ?? words.readerChapterNext : named;
  return FocusTurn(
    section: at,
    lengths: _lengths(r),
    title: title,
    label: title == count ? null : count,
    minutes: ReadingPace(pace).section(facts),
    waits: waits,
    canLookBack: r.chapter(r.href) != null && _looksBack(session),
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
  canLookBack: r.chapter(r.href) != null && _looksBack(session),
);

void passTitle(ReadingSession r, String title) {
  final skip = openingAfterTitle(r.text, title);
  if (skip == 0) return;
  unawaited(r.journal.observe(r.href, r.text, 0, skip));
  r.seek(skip);
}
