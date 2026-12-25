import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../components.dart';
import '../guest/hand_panel.dart' show handNamed;
import '../i18n/language.dart';
import '../library_session.dart';
import '../portrait_dock.dart';
import '../remote_screen.dart';
import '../shelf_player.dart';
import 'handed.dart';

class TvStrip extends ShelfPlayer {
  const TvStrip(this.session, this.tv, {this.collapse = 0, super.key});
  final LibrarySession session;
  final RemoteNow tv;
  final double collapse;

  @override
  Widget atCollapse(double fraction) =>
      TvStrip(session, tv, collapse: fraction, key: key);

  bool get _hands =>
      tv.handoff != null && !session.tvOffer.declined(tv.handoff!.id);

  void _page(BuildContext context) =>
      showRemote(context, session, tv.id, tv.name);

  Future<void> _playPause(BuildContext context) async {
    Haptics.press();
    try {
      await RemoteControl(
        session.api,
      ).command(tv.id, tv.playing ? 'pause' : 'play');
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final handed = _hands ? tv.handoff : null;
    final types = handed == null && tv.field != null;
    final (title, line) = switch (handed) {
      final handed? => (handNamed(w, handed.kind), w.withTvFrom(tv.name)),
      null when types => (w.withTvType(tv.name), tv.field!.label),
      null when tv.reading => (
        tv.book.title,
        [tv.name, ?tv.chapter].join(' · '),
      ),
      null => (w.withTvTitle, tv.name),
    };
    final plays =
        handed == null &&
        !types &&
        tv.reading &&
        tv.mode != 'pages' &&
        tv.can('back');
    final mark = handed != null
        ? handMark(handed.kind)
        : types
        ? Icons.keyboard_outlined
        : tv.reading
        ? null
        : Icons.tv;
    final ink = Tones.of(context).ink;
    return GlassSurface.dock(
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.35,
        child: SizedBox(
          height: PortraitDock.height,
          child: Row(
            children: [
              Expanded(
                child: Press(
                  '$title. $line. ${w.withTvTitle}',
                  handed == null
                      ? () => _page(context)
                      : () => session.takeHanded?.call(tv),
                  Padding(
                    padding: const EdgeInsetsDirectional.only(start: 12),
                    child: Row(
                      spacing: 10,
                      children: [
                        SizedBox.fromSize(
                          size: PortraitDock.seat,
                          child: Center(
                            child: mark == null
                                ? BookCover(
                                    session,
                                    tv.book,
                                    PortraitDock.seat.height,
                                    cut: CoverCut.seated,
                                  )
                                : WpGlyph(mark, size: 24, color: ink),
                          ),
                        ),
                        Expanded(
                          child: Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Flexible(
                                child: text(
                                  title,
                                  17 - collapse,
                                  weight: FontWeight.w600,
                                  lines: 1,
                                  height: 1.15,
                                  tracking: -.32,
                                ),
                              ),
                              Flexible(child: _line(context, line)),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  grow: false,
                  feel: true,
                ),
              ),
              if (handed != null)
                Press(
                  w.withTvNotNow,
                  () => session.tvOffer.decline(handed.id),
                  SizedBox.square(
                    dimension: PortraitDock.height,
                    child: Center(
                      child: WpGlyph(Icons.close, size: 18, color: ink),
                    ),
                  ),
                  feel: true,
                )
              else if (plays)
                PhoneTransport(
                  tv.playing ? w.readerPlaybackPause : w.settingsPlay,
                  tv.playing ? TransportMark.pause : TransportMark.play,
                  () => unawaited(_playPause(context)),
                  mini: true,
                )
              else
                Padding(
                  padding: const EdgeInsetsDirectional.only(end: 14, start: 8),
                  child: WpGlyph(Icons.keyboard_arrow_up, size: 24, color: ink),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _line(BuildContext context, String line) {
    final quiet = GlassSurface.quiet(context, Tones.of(context).coverCaption);
    return Row(
      spacing: 5,
      children: [
        WpGlyph(Icons.tv, size: 13, color: quiet),
        Flexible(
          child: text(
            line,
            14,
            lines: 1,
            height: 1.16,
            color: quiet,
            phone: PhoneText.note,
          ),
        ),
      ],
    );
  }
}
