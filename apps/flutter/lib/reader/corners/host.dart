import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/haptics.dart';
import '../components.dart';
import '../display_options.dart';
import '../focus/palette.dart';
import '../grown_from.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../listen_menu.dart';
import '../music/dock.dart';
import '../music/picker.dart';
import '../page_middle.dart';
import '../page_tone.dart';
import '../place_store.dart';
import '../player_pull.dart';
import '../reading_session.dart';
import '../reading_tools.dart';
import '../returning/desk.dart';
import '../themes/dress.dart';
import 'corners.dart';
import 'middles.dart';
import 'more_menu.dart';
import 'place_pill.dart';

class CornerActs {
  const CornerActs({
    required this.close,
    required this.reveal,
    required this.hide,
    required this.contents,
    required this.places,
    required this.find,
    this.look,
    this.ask,
    this.talk,
    this.notebook,
    this.stage,
  });
  final FocusNode? stage;
  final VoidCallback close, reveal, hide, contents, places, find;
  final VoidCallback? ask, talk, notebook;
  final ValueChanged<Growth?>? look;
}

class CornersHost extends StatelessWidget {
  const CornersHost(
    this.session,
    this.book,
    this.r, {
    required this.acts,
    required this.places,
    this.player,
    this.returning,
    required this.shown,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final CornerActs acts;
  final Places? places;
  final ListenController? player;
  final ReturnDesk? returning;
  final bool shown;

  ReadingWay get way => r.listening
      ? ReadingWay.listen
      : r.focus
      ? ReadingWay.focus
      : ReadingWay.page;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([
      r.turns,
      r.holding,
      session.focusProfile,
      returning,
    ]),
    builder: (context, _) {
      final (tones, strength) = _light(context);
      final heard = MediaQuery.accessibleNavigationOf(context);
      final up = switch (way) {
        ReadingWay.focus => !r.playing && !r.turns.active && !r.holding.value,
        ReadingWay.listen => shown || heard,
        ReadingWay.page => shown || heard || (returning?.visit.leaf ?? false),
      };
      final route = ModalRoute.of(context);
      final arrives = way == ReadingWay.listen && route is ReaderRoute<Object?>;
      return ToneScope(
        tones,
        child: DefaultTextStyle(
          style: Theme.of(context).textTheme.bodyMedium!,
          child: FadedGlass.over(
            arrives
                ? route.animation!.drive(
                    CurveTween(
                      curve: const Interval(.55, .95, curve: Curves.easeOut),
                    ),
                  )
                : kAlwaysCompleteAnimation,
            Builder(builder: (context) => _corners(context, up, strength)),
          ),
        ),
      );
    },
  );

  (Tones, double) _light(BuildContext context) {
    final contrast =
        Tones.of(context) == Tones.contrast ||
        MediaQuery.highContrastOf(context);
    final dark = contrast ? Tones.contrast : Tones.phoneDark;
    switch (way) {
      case ReadingWay.page:
        final paper = PageTone.of(context, r).palette(context).background;
        return (pageControlsTone(context, paper), 1);
      case ReadingWay.listen:
        final paper = PageTone.from(
          context,
          r.look,
        ).palette(context).background;
        return (pageControlsTone(context, paper), 1);
      case ReadingWay.focus:
        final profile = session.focusProfile;
        if (!profile.loaded) return (dark, 1);
        final kept = profile.collection;
        final paint = FocusPaint(
          kept.dressed(focusDress(r.look, PageTone.from(context, r.look))),
          font: kept.own ? profile.family : r.pageFamily,
          brightness: kept.brightness,
          contrast: contrast,
        );
        if (paint.lit(paint.background).computeLuminance() > .179) {
          return (Tones.paper, 1);
        }
        return (dark, kept.brightness.clamp(60, 100) / 100);
    }
  }

  Widget _corners(BuildContext context, bool up, double strength) {
    final (top, bottom) = switch ((way, player)) {
      (ReadingWay.page, _) => (_pill(), PagePlace(r)),
      (ReadingWay.focus, _) => (_pill(), FocusPaceCapsule(r)),
      (ReadingWay.listen, final p?) => (_pill(), ListenRate(p)),
      _ => (null, null),
    };
    return ReadingCorners(
      r,
      way: way,
      shown: up,
      strength: strength,
      close: acts.close,
      choose: _choose,
      more: (anchor) => _menu(anchor).open(anchor),
      places: places,
      openPlaces: acts.places,
      mark: () => unawaited(_mark(context)),
      reveal: way == ReadingWay.page ? acts.reveal : null,
      top: top,
      tall: way != ReadingWay.listen,
      bottom: returning?.foot(context) ?? bottom,
      edge: way == ReadingWay.page ? PageScrubber(r) : null,
    );
  }

  Widget _pill() => PlacePill(
    session,
    book,
    r,
    way,
    key: ValueKey((r, way)),
    player: player,
    returning: returning,
    look: acts.look,
    contents: () => _quiet(acts.contents),
  );

  void _choose(ReadingWay next) {
    FocusManager.instance.primaryFocus?.unfocus();
    if (next != ReadingWay.listen) acts.stage?.requestFocus();
    switch (next) {
      case ReadingWay.focus:
        r.mode(true);
      case ReadingWay.listen:
        r.listen();
      case ReadingWay.page:
        r.mode(false);
    }
    acts.reveal();
  }

  Future<void> _mark(BuildContext context) async {
    final kept = places;
    if (kept == null) return;
    Haptics.set();
    await kept.toggle(r);
    if (context.mounted && kept.error != null) {
      toast(context, humanError(kept.error!));
    }
  }

  Future<void> _themes(BuildContext anchor, ReadingTools tools) async {
    final uncovers = way == ReadingWay.page && shown;
    if (uncovers) acts.hide();
    await tools.themes(anchor);
    if (uncovers) acts.reveal();
  }

  void _quiet(VoidCallback run) {
    r.stopVoice?.call();
    r.pause();
    run();
  }

  ReadingMenu _menu(BuildContext anchor) {
    final tools = ReadingTools(session, book, r);
    final asks = session.reader.canAsk && !session.offline;
    final music = r.music, own = _own(anchor);
    return ReadingMenu(
      ask: acts.ask,
      talk: acts.talk,
      xray: asks ? () => _quiet(() => tools.xray(anchor)) : null,
      contents: () => _quiet(acts.contents),
      find: () => _quiet(acts.find),
      themes: () => unawaited(_themes(anchor, tools)),
      own: own.rows,
      closed: own.finish,
      music: music == null || !music.offered
          ? null
          : () => unawaited(
              music.on
                  ? showMusicCard(
                      anchor,
                      music,
                      origin: AlignmentDirectional.bottomEnd,
                    )
                  : openMusic(anchor, session, music.choices),
            ),
      notebook: acts.notebook,
    );
  }

  ListenRows _own(BuildContext anchor) => switch ((way, player)) {
    (ReadingWay.listen, final p?) => listenRows(anchor, p, book.title),
    _ => (finish: () {}, rows: const []),
  };
}
