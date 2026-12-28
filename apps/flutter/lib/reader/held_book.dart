import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../domain/reading_pace.dart';
import 'artwork.dart';
import 'book_labels.dart';
import 'book_standing.dart';
import 'chapter_name.dart';
import 'facts.dart';
import 'front/cover_faces.dart';
import 'held_card.dart';
import 'held_catch_up.dart';
import 'held_facts.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listening/heard_cover.dart';
import 'listening/heard_words.dart';
import 'listening_dock.dart';
import 'player_seat.dart';
import 'reading_spot.dart';

enum HeldMove {
  focus(ReadingWay.focus),
  listen(ReadingWay.listen),
  page(ReadingWay.page),
  bookmark(null),
  contents(null),
  about(null),
  tv(null);

  const HeldMove(this.way);
  final ReadingWay? way;

  static HeldMove? of(ReadingWay? way) =>
      way == null ? null : values.where((move) => move.way == way).firstOrNull;
}

class HeldBook implements HeldFacts {
  const HeldBook(
    this.session,
    this.book,
    this.way,
    this.detail, {
    required this.moves,
    this.changes,
    this.heard = false,
  }) : lines = null,
       catchUp = null;

  const HeldBook.reading(
    this.session,
    this.book,
    this.way, {
    required List<List<String>> Function(ReaderStrings words) this.lines,
    required Listenable this.changes,
    this.catchUp,
  }) : detail = null,
       heard = false,
       moves = const {HeldMove.about, HeldMove.contents};

  @override
  String get title => book.title;
  @override
  PlayerSeat get seat =>
      PlayerSeat(CoverFaces.shapeOf(session, book), heard: heard);
  @override
  bool get offers => lines != null || moves.isNotEmpty;

  factory HeldBook.spot(
    LibrarySession session,
    ReadingSpot spot,
    ReadingPace pace,
  ) => HeldBook(
    session,
    spot.book,
    spot.way,
    (words) => [
      ?shortChapter(words, spot.chapterSaid, spot.chapterTitle),
      ?switch (spot.ready) {
        final ready? => _chapterLeft(
          words,
          ready.look.pace
              .remaining(
                ready.sections,
                ready.href,
                ready.offset,
                ready.printed,
              )
              .chapter,
        ),
        null => switch (pace.minutes(
          spot.book.wordsLeft,
          spot.book.minutesLeft,
        )) {
          final minutes? => bookTimeLeft(words, minutes),
          null =>
            spot.here
                ? words.readerChapterShare(spot.percent)
                : words.readSoFarShort(spot.book),
        },
      },
    ],
    moves: _moves(session),
  );

  HeldBook.recorded(this.session, this.book, String said)
    : way = ReadingWay.listen,
      lines = null,
      catchUp = null,
      changes = null,
      heard = true,
      moves = const {HeldMove.about},
      detail = ((_) => [if (said.isNotEmpty) said]);

  factory HeldBook.listening(LibrarySession session, ListeningItem item) =>
      HeldBook(
        session,
        item.book,
        ReadingWay.listen,
        switch (item.voice) {
          final voice? => (words) => [
            ?voice.chapterIn(words),
            if (countsDown(voice.r))
              words.readerListeningLeft(voice.minutesLeft, voice.minutesLeft),
          ],
          null => item.player.whereNow,
        },
        moves: item.heard
            ? {
                if (session.tvOffer.on) HeldMove.tv,
                if (item.player.shelved != null) HeldMove.about,
                if (item.player.chapters.length > 1) HeldMove.contents,
              }
            : _moves(session),
        changes: item.player,
        heard: item.heard,
      );

  final LibrarySession session;
  final CatalogBook book;
  final ReadingWay way;
  final List<String> Function(ReaderStrings words)? detail;
  final List<List<String>> Function(ReaderStrings words)? lines;
  final Set<HeldMove> moves;
  final Listenable? changes;
  final HeldCatchUp? catchUp;
  final bool heard;

  @override
  Widget cover() => heard
      ? HeardCover(session, book, PlayerSeat.cardOf(heard: true).size)
      : BookCover(session, book, 56, cut: CoverCut.whole);

  @override
  Widget card(HeldHand hand) => HeldCard(
    this,
    head: hand.head,
    shown: hand.shown,
    across: hand.across,
    settle: hand.settle,
    open: hand.open,
    choose: (move) => move.way == way ? hand.open() : hand.choose(move),
    leave: hand.leave,
  );

  List<String> told(ReaderStrings words) => [
    ...?lines?.call(words).map(Facts.joined),
    if (detail case final detail?) Facts.joined(detail(words)),
  ];

  static Set<HeldMove> _moves(LibrarySession session) => {...HeldMove.values}
    ..removeAll({
      if (session.offline) HeldMove.bookmark,
      if (!session.tvOffer.on) HeldMove.tv,
    });

  static String? _chapterLeft(ReaderStrings words, int? minutes) =>
      minutes == null ? null : words.readerHoldMinutesLeft(minutes, minutes);
}
