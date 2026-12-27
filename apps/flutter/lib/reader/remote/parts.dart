import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/cover_size.dart';
import '../../data/reading_settings.dart';
import '../../data/remote.dart';
import '../../data/word_lookup.dart';
import '../../domain/narration.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../corners/room.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'desk.dart';
import 'passage.dart';
import 'words.dart';

class RemoteTransport extends StatelessWidget {
  const RemoteTransport(this.desk, this.now, {super.key});
  final RemoteDesk desk;
  final RemoteNow now;

  void _step(String action) {
    Haptics.press();
    unawaited(desk.send(action));
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, way = desk.way;
    if (way == null || way == ReadingWay.page) {
      return Row(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          Flexible(
            child: _PageKey(
              w.tvRemotePreviousPage,
              Icons.chevron_left_rounded,
              () => _step('previous'),
            ),
          ),
          const SizedBox(width: 14),
          Flexible(
            child: _PageKey(
              w.tvRemoteNextPage,
              Icons.chevron_right_rounded,
              () => _step('next'),
            ),
          ),
        ],
      );
    }
    final steps = now.can('back');
    final listens = way == ReadingWay.listen;
    Widget space() => const Flexible(child: SizedBox(width: 58));
    return Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        if (steps) ...[
          PhoneTransport(
            listens ? w.remoteBackSeconds : w.remoteBackSentence,
            TransportMark.previous,
            () => _step('back'),
            size: 42,
          ),
          space(),
        ],
        PhoneTransport(
          now.playing ? w.readerPlaybackPause : w.settingsPlay,
          now.playing ? TransportMark.pause : TransportMark.play,
          () {
            Haptics.press();
            desk.playPause();
          },
          size: 64,
        ),
        if (steps) ...[
          space(),
          PhoneTransport(
            listens ? w.remoteOnSeconds : w.remoteOnSentence,
            TransportMark.next,
            () => _step('forward'),
            size: 42,
          ),
        ],
      ],
    );
  }
}

class _PageKey extends StatelessWidget {
  const _PageKey(this.label, this.icon, this.run);
  final String label;
  final IconData icon;
  final VoidCallback run;

  static const _height = 92.0;

  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    GlassSurface(
      radius: UiCorner.sheet,
      child: SizedBox(
        height: _height,
        width: 168,
        child: Center(
          child: WpGlyph(icon, size: 40, color: Tones.of(context).ink),
        ),
      ),
    ),
    radius: UiCorner.sheet,
  );
}

class RemotePace extends StatelessWidget {
  const RemotePace(this.desk, this.now, {super.key});
  final RemoteDesk desk;
  final RemoteNow now;

  static const _step = 25;

  int _next(int speed, int sign) {
    if (desk.way == ReadingWay.listen) {
      final rates = [for (final rate in listenRates) (rate * 100).round()];
      return sign > 0
          ? rates.firstWhere((rate) => rate > speed, orElse: () => rates.last)
          : rates.lastWhere((rate) => rate < speed, orElse: () => rates.first);
    }
    final steps = sign > 0 ? speed ~/ _step : (speed / _step).ceil();
    return ((steps + sign) * _step).clamp(
      now.slowest ?? speed,
      now.fastest ?? speed,
    );
  }

  @override
  Widget build(BuildContext context) {
    final speed = now.speed;
    if (speed == null || !now.can('speed')) return const SizedBox.shrink();
    final w = context.words, tones = Tones.of(context);
    void hurry(int sign) {
      final next = _next(speed, sign);
      if (next == speed) return Haptics.limit();
      Haptics.set();
      desk.pace(next);
    }

    Widget key(String label, IconData icon, int sign) => Press(
      label,
      () => hurry(sign),
      SizedBox.square(
        dimension: CornerRoom.size,
        child: Center(child: WpGlyph(icon, size: 20, color: tones.ink)),
      ),
    );
    final said = desk.way == ReadingWay.listen
        ? w.figures(
            '${(speed / 100).toStringAsFixed(speed % 10 == 0 ? 1 : 2)}×',
          )
        : w.remotePace(speed);
    return GlassSurface(
      child: SizedBox(
        height: CornerRoom.size,
        child: Row(
          children: [
            key(w.remoteSlower, Icons.remove, -1),
            Expanded(
              child: Semantics(
                liveRegion: true,
                label: desk.way == ReadingWay.listen
                    ? said
                    : w.remoteWords(speed),
                excludeSemantics: true,
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Text(
                    said,
                    maxLines: 1,
                    style: type(16, weight: FontWeight.w500, color: tones.ink)
                        .copyWith(
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                  ),
                ),
              ),
            ),
            key(w.remoteFaster, Icons.add, 1),
          ],
        ),
      ),
    );
  }
}

class RemoteStage extends StatelessWidget {
  const RemoteStage(
    this.session,
    this.book,
    this.passage, {
    required this.height,
    required this.reads,
    required this.turn,
    required this.lines,
    required this.look,
    super.key,
  });
  final LibrarySession session;
  final TvLines? lines;
  final Future<void> Function(PickedWord word) look;
  final CatalogBook book;
  final String? passage;
  final double height;
  final bool reads;
  final VoidCallback turn;

  @override
  Widget build(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    final words = passage;
    final showsText = reads && words != null;
    return AnimatedSwitcher(
      duration: motion(context, 250),
      child: reads && lines != null
          ? RemoteWords(
              lines!,
              key: const ValueKey('remote.words'),
              height: height,
              turn: turn,
              look: look,
            )
          : showsText
          ? Press(
              w.settingsListen,
              turn,
              key: const ValueKey('remote.passage'),
              SizedBox(
                height: height,
                width: double.infinity,
                child: ShaderMask(
                  blendMode: BlendMode.dstIn,
                  shaderCallback: (box) => const LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [Color(0xff000000), Color(0x00000000)],
                    stops: [.78, 1],
                  ).createShader(box),
                  child: Semantics(
                    label: '${w.tvRemoteOnTvNow}. $words',
                    excludeSemantics: true,
                    child: ClipRect(
                      child: OverflowBox(
                        alignment: Alignment.topLeft,
                        maxHeight: double.infinity,
                        child: Text(
                          words,
                          style: type(
                            22,
                            book: true,
                            height: 1.5,
                            color: tones.ink,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              grow: false,
              radius: 8,
            )
          : Press(
              words == null ? book.title : w.tvRemoteOnTvNow,
              words == null ? () {} : turn,
              key: const ValueKey('remote.cover'),
              SizedBox(
                height: height,
                child: Center(
                  child: BookCover(
                    session,
                    book,
                    height,
                    lifted: true,
                    cut: CoverCut.own,
                    most: 1.3,
                  ),
                ),
              ),
              grow: false,
              radius: 8,
            ),
    );
  }
}

class RemoteLight extends StatelessWidget {
  const RemoteLight(this.session, this.book, this.child, {super.key});
  final LibrarySession session;
  final CatalogBook? book;
  final Widget child;

  @override
  Widget build(BuildContext context) => switch (book) {
    final book? when Tones.of(context).isDark => FutureBuilder(
      key: ValueKey(book.id),
      initialData: session.lastCover(book.id)?.imageProvider,
      future: session.cover(book.id, CoverSize.tint),
      builder: (context, cover) => BookLight(
        session,
        book,
        child,
        immersive: cover.data != null,
        dim: cover.data == null ? .16 : .09,
      ),
    ),
    final book => BookLight(session, book, child, dim: .16),
  };
}
