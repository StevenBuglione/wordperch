import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'chapter_name.dart';
import 'front/couch/lit.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'tv/foot.dart';
import 'tv/go.dart';
import 'tv/pages.dart';
import 'tv/spoken.dart';

class TvListen extends StatelessWidget {
  const TvListen(this.session, this.book, this.player, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;

  static const _cover = Size(394, 590), _wide = 1210.0;

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: Builder(
      builder: (context) => Stack(
        fit: StackFit.expand,
        children: [
          BookSky(session, book),
          Positioned(
            left: 96,
            top: 0,
            bottom: TvPages.foot + 20,
            width: _wide,
            child: _words(context),
          ),
          Positioned(
            right: 96,
            top: 140,
            width: _cover.width,
            child: _side(context),
          ),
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

  Widget _side(BuildContext context) {
    final words = context.words;
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.3,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          BookCover(
            session,
            book,
            _cover.height,
            lifted: true,
            alignment: Alignment.topLeft,
          ),
          gap(36),
          text(
            chapterLine(words, player.r) ?? words.readerOpeningPages,
            33,
            weight: FontWeight.w600,
            lines: 2,
          ),
          gap(8),
          text(book.title, 27, color: white.withValues(alpha: .84), lines: 1),
        ],
      ),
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
    return RepaintBoundary(
      child: ShaderMask(
        blendMode: BlendMode.dstIn,
        shaderCallback: (box) => const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color(0x00000000),
            Color(0xff000000),
            Color(0xff000000),
            Color(0x00000000),
          ],
          stops: [.03, .17, .8, 1],
        ).createShader(box),
        child: TvSpoken(player),
      ),
    );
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
