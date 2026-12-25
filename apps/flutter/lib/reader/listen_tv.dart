import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'chapter_name.dart';
import 'front/couch/lit.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'tv/foot.dart';
import 'tv/go.dart';
import 'tv/pages.dart';
import 'tv/side.dart';
import 'tv/spoken.dart';

class TvListen extends StatelessWidget {
  const TvListen(this.session, this.book, this.player, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: Builder(
      builder: (context) => Stack(
        fit: StackFit.expand,
        children: [
          BookSky(session, book),
          Positioned(
            left: TvSide.edge,
            top: 0,
            bottom: TvPages.foot + 20,
            width: TvSide.words,
            child: _words(context),
          ),
          TvSide(session, book, player.r),
          _foot(context),
        ],
      ),
    ),
  );

  Widget _foot(BuildContext context) {
    final words = context.words;
    final minutes = math.max(1, player.chapterMinutes.round());
    final ends = DateTime.now().add(Duration(minutes: minutes));
    return TvFoot(
      share: player.position,
      left: words.readerMinutesLeftInChapter(minutes),
      right: player.canPause
          ? words.tvListenEndsAt(
              MaterialLocalizations.of(
                context,
              ).formatTimeOfDay(TimeOfDay.fromDateTime(ends)),
            )
          : words.tvListenPaused,
    );
  }

  Widget _words(BuildContext context) {
    final words = context.words, r = player.r;
    if (player.remaining > 0) {
      return _notice(
        words.tvListenStartsIn(player.remaining),
        chapterLine(words, r, (r.section + 1, 0)) ?? words.readerChapterNext,
        words.readerChapterContinue,
      );
    }
    if (player.ended) {
      return _notice(book.title, words.focusTurnEnd, words.readerFinishBook);
    }
    if (player.error != null) {
      return Center(
        child: text(words.readerListenTvNoVoice, 40, align: TextAlign.center),
      );
    }
    return RepaintBoundary(child: TvSpoken(player));
  }

  Widget _notice(String above, String title, String doing) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(above, 31, color: white.withValues(alpha: .84), lines: 1),
      gap(14),
      text(title, 88, book: true, weight: FontWeight.w500, lines: 3),
      gap(38),
      TvGo(doing),
    ],
  );
}
