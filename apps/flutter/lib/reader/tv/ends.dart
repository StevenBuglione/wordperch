import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart' show ReadingWay;
import '../../domain/focus_turn.dart';
import '../../domain/printed_chapters.dart';
import '../../domain/test_me.dart';
import '../chapter_end.dart';
import '../chapter_reading.dart';
import '../finished_book.dart';
import '../focus/turn_stage.dart';
import '../focus/turns.dart';
import '../i18n/language.dart';
import '../kept_place.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../past_chapter.dart';
import '../reading_session.dart';
import '../test_me/open.dart';
import '../tv_controls.dart';
import '../words_ahead.dart';

class TvEnds {
  TvEnds(
    this.context,
    this.session,
    this.book,
    this.tv, {
    required this.load,
    required this.close,
  }) {
    tv.onEnd = reached;
    r.playback.endAfter = r.chapterEndAfter;
  }
  final BuildContext context;
  final LibrarySession session;
  final CatalogBook book;
  final TvControls tv;
  final Future<void> Function(int section, int offset) load;
  final VoidCallback close;
  TestRound? _round;

  ReadingSession get r => tv.r;
  TurnStage get stage => r.turns;

  bool reached({bool stops = false}) {
    if (!context.mounted || r.original) return false;
    if (stage.active) return true;
    final at = r.section, way = tv.way;
    final to = r.nextChapter, inFile = to.section == at;
    final last = !inFile && r.following == null;
    if (!inFile &&
        !last &&
        (r.chapterGoesOn || !stops && r.chapter(r.href) == null)) {
      return false;
    }
    final waits =
        stops ||
        way == ReadingWay.focus && r.stretch.finishedChapter() ||
        way != ReadingWay.listen && MediaQuery.accessibleNavigationOf(context);
    final words = context.words, past = r.pastHere;
    final turn = last
        ? turnToEnd(words, session, r, book: book.title)
        : turnToNext(words, session, r, pace: _pace(way), waits: waits);
    if (last) unawaited(r.complete(way.name, automatic: true));
    _round = null;
    stage.show(
      turn,
      TurnActs(
        advance: () => last ? Future.value(false) : _next(at, to, way, turn),
        begin: () => _begin(way),
        leave: (choice) => _leave(choice, past),
      ),
    );
    unawaited(_findTest(at));
    return true;
  }

  int _pace(ReadingWay way) => way == ReadingWay.listen
      ? (ListenController.wordsAMinute * (tv.voice?.rate ?? 1)).round()
      : r.wpm;

  Future<void> _findTest(int at) async {
    if (r.chapter(r.href) == null) return;
    await r.save().onError<Object>((_, _) => false);
    final found = await testRoundFor(session, book);
    if (found == null || !stage.active || r.section != at) return;
    _round = found;
    stage.offerTest();
  }

  Future<bool> _next(
    int at,
    BookPoint to,
    ReadingWay way,
    FocusTurn turn,
  ) async {
    if (!context.mounted || r.section != at) return false;
    if (to.section == at) {
      unawaited(r.journal.observe(r.href, r.text, r.offset, to.offset));
      r.seek(to.offset);
    } else {
      unawaited(r.complete(way.name, automatic: true));
      await load(to.section, 0);
    }
    if (!context.mounted || r.section != to.section) return false;
    if (way == ReadingWay.focus) passTitle(r, turn);
    return true;
  }

  void _begin(ReadingWay way) {
    stage.clear();
    if (!context.mounted) return;
    final here = ModalRoute.of(context)?.isCurrent == true;
    switch (way) {
      case ReadingWay.focus when here && !r.playing:
        r.start();
      case ReadingWay.listen:
        tv.play();
      case _:
    }
  }

  void _leave(TurnChoice choice, PastChapter? past) {
    final round = _round;
    switch (choice) {
      case TurnChoice.close:
        stage.clear();
        close();
      case TurnChoice.review when past != null:
        unawaited(_visit(() => lookBack(context, session, book, r, past)));
      case TurnChoice.test when round != null:
        unawaited(_visit(() => _test(round)));
      case TurnChoice.proceed:
        unawaited(_visit(_finish));
      case _:
        stage.clear();
        if (r.focus) r.seek(r.playback.position);
    }
  }

  Future<void> _visit(Future<void> Function() go) async {
    stage.wait();
    final from = (r.section, r.offset);
    await go();
    if ((r.section, r.offset) != from) stage.clear();
  }

  Future<void> _test(TestRound round) async {
    final left = await openTestMe(context, session, book, round);
    final line = left?.line;
    if (line == null || !context.mounted) return;
    await readAt(context, r, (line.href, line.start));
  }

  Future<void> _finish() async {
    await keepPlace(context, r);
    if (!context.mounted || ModalRoute.of(context)?.isCurrent != true) return;
    await finishBook(context, session, book);
    if (!context.mounted || ModalRoute.of(context)?.isCurrent != true) return;
    stage.clear();
    close();
  }
}
