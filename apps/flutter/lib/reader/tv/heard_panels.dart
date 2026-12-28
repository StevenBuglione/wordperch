import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/book_outline.dart';
import '../corners/icons.dart';
import '../i18n/language.dart';
import '../listening/heard_book.dart';
import '../listening/heard_words.dart';
import 'pause/cards.dart';
import 'pause/desk.dart';
import 'pause/info.dart';
import 'pause/panels.dart' show BookPanel;

List<PausePanel> heardPanels(
  ReaderStrings words,
  HeardBook book, {
  required VoidCallback close,
  VoidCallback? about,
  VoidCallback? music,
}) {
  final chapters = book.chapters, at = book.chapterHere ?? -1;
  PauseCard tool(String name, IconData icon, VoidCallback run) => (
    name: name,
    run: run,
    face: (_, lit) => PauseToolCard(name, icon: icon, lit: lit),
  );
  void go(int chapter) => unawaited(book.goToChapter(chapter));

  PauseCard chapter(int i) {
    final one = chapters[i], name = one.name?.trim() ?? '';
    final number = name.isEmpty ? one.number : saidNumber(name);
    return (
      name: [
        book.chapterNamed(words, i),
        if (i == at) words.listenPlayingNow,
        if (i < at) words.libraryBookCompleted,
      ].join(', '),
      run: () => go(i),
      face: (_, lit) => PauseChapterCard(
        (
          number: number,
          name: name.isEmpty
              ? book.chapterNamed(words, i)
              : number == null
              ? name
              : onlyItsNumber(name, number)
              ? null
              : withoutItsNumber(name, number),
          time: book.lengthOf(words, one),
          here: i == at,
          read: i < at,
        ),
        lit: lit,
        now: words.listenPlayingNow,
      ),
    );
  }

  final fromStart = book.inPart(words)
      ? words.listenPartFromStart
      : words.tvPauseFromStart;
  return [
    PausePanel(
      BookPanel.info,
      words.tvPauseInfo,
      width: PauseToolCard.width,
      beside: PauseFacts(null, book.title, book.facts(words), switch ([
        ?book.leftOutIn(words),
        ?book.about,
      ]) {
        [] => null,
        final told => told.join('\n'),
      }),
      cards: [
        if (book.timeAt() != null)
          tool(fromStart, Icons.replay, () => book.seek(0))
        else if (at >= 0)
          tool(fromStart, Icons.replay, () => go(at)),
        if (about != null)
          tool(words.tvPauseBookPage, CornerIcons.about, about),
      ],
    ),
    if (chapters.length > 1)
      PausePanel(
        BookPanel.chapters,
        words.libraryBookChapters,
        width: PauseChapterCard.width,
        first: math.max(0, at),
        cards: [for (var i = 0; i < chapters.length; i++) chapter(i)],
      ),
    PausePanel(
      BookPanel.more,
      words.readerMore,
      width: PauseToolCard.width,
      cards: [
        if (at > 0)
          tool(
            words.listenPreviousChapter,
            Icons.skip_previous_rounded,
            () => go(at - 1),
          ),
        if (at >= 0 && at < chapters.length - 1)
          tool(
            words.listenNextChapter,
            Icons.skip_next_rounded,
            () => go(at + 1),
          ),
        if (music != null) tool(words.musicTitle, CornerIcons.music, music),
        tool(words.clientCloseBook, CornerIcons.close, close),
      ],
    ),
  ];
}
