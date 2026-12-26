import 'dart:async';

import '../../domain/focus_turn.dart';
import '../../domain/reading_pace.dart';
import '../chapter_name.dart';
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
  final printed = r.printed, begun = printed?.at(at + 1, 0);
  final chapter = switch (begun) {
    null => facts?['chapter'] as int?,
    _ => chapterNumber(r, (at + 1, 0)),
  };
  final named = begun == null
      ? (facts?['title'] as String?)?.trim() ?? ''
      : chapterTitleOf(r, (at + 1, 0));
  final count = chapter == null ? null : words.libraryChapter(chapter);
  final title = named.isEmpty ? count ?? words.readerChapterNext : named;
  return FocusTurn(
    section: at,
    lengths: _lengths(r),
    title: title,
    label: title == count ? null : count,
    minutes: switch (begun) {
      final begun? => switch (printed!.between(begun.from, begun.to)) {
        (:final words, :final minutes, letters: _) => ReadingPace(
          pace,
        ).minutes(words, minutes),
      },
      null => ReadingPace(pace).section(facts),
    },
    waits: waits,
    canLookBack: r.closing != null && _looksBack(session),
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
  canLookBack: r.closing != null && _looksBack(session),
);

void passTitle(ReadingSession r, String title) {
  final skip = openingAfterTitle(r.text, title);
  if (skip == 0) return;
  unawaited(r.journal.observe(r.href, r.text, 0, skip));
  r.seek(skip);
}
