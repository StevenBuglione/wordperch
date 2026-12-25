import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'front/couch/lit.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'tv/foot.dart';
import 'tv/pages.dart';
import 'tv/side.dart';
import 'tv/spoken.dart';
import 'tv/turn.dart';

class TvListen extends StatelessWidget {
  const TvListen(this.session, this.book, this.player, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: ListenableBuilder(
      listenable: player.r.turns,
      builder: (context, _) => Stack(
        fit: StackFit.expand,
        children: [
          BookSky(session, book),
          Positioned(
            left: TvSide.edge,
            top: 0,
            bottom: TvPages.foot + 20,
            width: TvSide.words,
            child: AnimatedSwitcher(
              duration: motion(context, 420),
              child: player.r.turns.active ? TvTurn(player.r) : _words(context),
            ),
          ),
          TvSide(session, book, player.r),
          if (!player.r.turns.active) _foot(context),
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
      right: player.preparing
          ? words.tvListenGettingReady
          : player.canPause
          ? words.tvListenEndsAt(
              MaterialLocalizations.of(
                context,
              ).formatTimeOfDay(TimeOfDay.fromDateTime(ends)),
            )
          : words.tvListenPaused,
    );
  }

  Widget _words(BuildContext context) {
    final words = context.words;
    if (player.error != null) {
      return Center(
        child: text(words.readerListenTvNoVoice, 40, align: TextAlign.center),
      );
    }
    return RepaintBoundary(child: TvSpoken(player));
  }
}
