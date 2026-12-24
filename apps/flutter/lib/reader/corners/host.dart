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
import '../i18n/language.dart';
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
import 'corners.dart';
import 'icons.dart';
import 'middles.dart';
import 'more_menu.dart';

class CornerActs {
  const CornerActs({
    required this.close,
    required this.reveal,
    required this.hide,
    required this.contents,
    required this.places,
    required this.find,
    this.ask,
    this.talk,
    this.about,
    this.notebook,
  });
  final VoidCallback close, reveal, hide, contents, places, find;
  final VoidCallback? ask, talk, about, notebook;
}

class CornersHost extends StatelessWidget {
  const CornersHost(
    this.session,
    this.book,
    this.r, {
    required this.acts,
    required this.places,
    this.player,
    required this.shown,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final CornerActs acts;
  final Places? places;
  final ListenController? player;
  final bool shown;

  ReadingWay get way => r.listening
      ? ReadingWay.listen
      : r.focus
      ? ReadingWay.focus
      : ReadingWay.page;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([r.turns, r.holding, session.focusProfile]),
    builder: (context, _) {
      final (tones, strength) = _light(context);
      final heard = MediaQuery.accessibleNavigationOf(context);
      final up = switch (way) {
        ReadingWay.focus => !r.playing && !r.turns.active && !r.holding.value,
        ReadingWay.listen => shown || heard,
        ReadingWay.page => shown || heard,
      };
      final corners = ToneScope(
        tones,
        child: Material(
          type: MaterialType.transparency,
          child: Builder(builder: (context) => _corners(context, up, strength)),
        ),
      );
      final route = ModalRoute.of(context);
      if (way != ReadingWay.listen || route is! ReaderRoute<Object?>) {
        return corners;
      }
      return FadedGlass.over(
        route.animation!.drive(
          CurveTween(curve: const Interval(.55, .95, curve: Curves.easeOut)),
        ),
        corners,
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
        final paper = PageTone.of(r).palette(context).background;
        return (pageControlsTone(context, paper), 1);
      case ReadingWay.listen:
        final paper = PageTone.from(r.look).palette(context).background;
        return (pageControlsTone(context, paper), 1);
      case ReadingWay.focus:
        final profile = session.focusProfile;
        if (!profile.loaded) return (dark, 1);
        final kept = profile.collection;
        final paint = FocusPaint(
          kept.current,
          font: profile.family,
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
      (ReadingWay.page, _) => (PagesLeft(r), PagePlace(r)),
      (ReadingWay.focus, _) => (FocusLeft(r), FocusPaceCapsule(r)),
      (ReadingWay.listen, final p?) => (ListenLeft(p), ListenRate(p)),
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
      bottom: bottom,
      edge: way == ReadingWay.page ? PageScrubber(r) : null,
    );
  }

  void _choose(ReadingWay next) {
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

  ReadingMenu _menu(BuildContext anchor) {
    final tools = ReadingTools(session, book, r);
    final asks = session.reader.canAsk && !session.offline;
    void quiet(VoidCallback run) {
      r.stopVoice?.call();
      r.pause();
      run();
    }

    final music = r.music, own = _own(anchor);
    return ReadingMenu(
      ask: acts.ask,
      talk: acts.talk,
      xray: asks ? () => quiet(() => tools.xray(anchor)) : null,
      contents: () => quiet(acts.contents),
      find: () => quiet(acts.find),
      places: () => quiet(acts.places),
      themes: () {
        if (way == ReadingWay.page) acts.hide();
        unawaited(tools.themes(anchor));
      },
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
      about: acts.about,
    );
  }

  ListenRows _own(BuildContext anchor) {
    final words = anchor.words;
    void turn(String key, bool on) => r.adjust(key, on ? 'off' : 'on');
    return switch ((way, player)) {
      (ReadingWay.focus, _) => (
        finish: () {},
        rows: [
          if (!r.playback.sentences)
            MenuRow(
              () => turn('focusVoice', r.look.focusVoice),
              words.readerReadAloud,
              CornerIcons.aloud,
              checked: r.look.focusVoice,
            ),
          MenuRow(
            () => turn('focusPause', r.look.linger),
            words.readerPausePunctuation,
            CornerIcons.pauses,
            checked: r.look.linger,
          ),
        ],
      ),
      (ReadingWay.listen, final p?) => listenRows(anchor, p, book.title),
      _ => (finish: () {}, rows: const []),
    };
  }
}
