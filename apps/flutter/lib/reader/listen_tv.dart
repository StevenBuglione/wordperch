import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../domain/reading_pace.dart';
import '../kit.dart';
import 'chapter_name.dart';
import 'front/couch/lit.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'tv/foot.dart';
import 'tv/pages.dart';
import 'tv/pause/book_pause.dart';
import 'tv/pause/host.dart';
import 'tv/pause/source.dart';
import 'tv/side.dart';
import 'tv/spoken.dart';
import 'tv/turn.dart';

class TvListen extends StatelessWidget {
  const TvListen(this.session, this.book, this.player, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;

  static final _sources = Expando<ListenSource>();
  ListenSource get _source => _sources[player] ??= ListenSource(player);

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: ListenableBuilder(
      listenable: player.r.turns,
      builder: (context, _) => Stack(
        fit: StackFit.expand,
        children: [
          BookSky(session, book),
          if (PauseHost.of(context) case final host?)
            BookPause(
              session,
              book,
              host,
              key: ObjectKey(player),
              source: _source,
              standing: true,
              playing: (context, {required covered}) => _playing(context),
            )
          else
            _playing(context),
        ],
      ),
    ),
  );

  Widget _playing(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      Positioned(
        left: TvSide.edge,
        top: 0,
        bottom: TvPages.rowClear,
        width: TvSide.words,
        child: AnimatedSwitcher(
          duration: motion(context, 420),
          child: player.r.turns.active
              ? TvTurn(player.r, key: ObjectKey(player.r.turns.turn))
              : _words(context),
        ),
      ),
      TvSide(session, book, player.r),
      if (!player.r.turns.active) _foot(context),
    ],
  );

  Widget _foot(BuildContext context) {
    final words = context.words;
    final left = _source.left(_source.here);
    final minutes = ReadingPace.told((left?.inSeconds ?? 0) / 60);
    final ends = DateTime.now().add(Duration(minutes: minutes));
    return TvFoot(
      share: _source.share(_source.here),
      left: left == null || !countsDown(player.r)
          ? ''
          : words.readerListeningLeft(minutes, minutes),
      right: player.preparing
          ? words.tvListenGettingReady
          : player.canPause && left == null
          ? null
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
