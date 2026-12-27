import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../bar_lift.dart';
import '../held_bar.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../portrait_dock.dart';
import '../shelf_player.dart';
import 'film_seat.dart';
import 'held_film.dart';
import 'words.dart';

class FilmStrip extends ShelfPlayer {
  const FilmStrip(
    this.session,
    this.card,
    this.doors, {
    this.collapse = 0,
    super.key,
  });
  final LibrarySession session;
  final VideoCard card;
  final FilmDoors doors;
  final double collapse;

  @override
  Widget atCollapse(double fraction) =>
      FilmStrip(session, card, doors, collapse: fraction, key: key);

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), words = context.words;
    final portrait = d.mobile && !d.short;
    final height = d.mobile ? PortraitDock.height : 62.0;
    final seat = FilmFrame.tall(
      d.mobile ? PortraitDock.seat.height : height - 14,
    );
    final name = filmName(words, card), line = filmLine(words, card);
    final held = HeldFilm(session.films, card, words, doors);
    void resume() {
      Haptics.press();
      doors.resume();
    }

    Widget row({VoidCallback? choices, bool picture = true}) =>
        MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.35,
          child: SizedBox(
            height: height,
            child: Row(
              children: [
                Expanded(
                  child: Press(
                    [words.watchResumeWhich(name), line].join(', '),
                    resume,
                    Padding(
                      padding: const EdgeInsetsDirectional.only(start: 12),
                      child: Row(
                        spacing: 10 - 2 * collapse,
                        children: [
                          if (picture)
                            FilmSeat(
                              session.filmSeats,
                              seat,
                              child: FilmStill(session.films, card, seat),
                            )
                          else
                            SizedBox.fromSize(size: seat),
                          Expanded(
                            child: _Words(name, line, 17 - 2 * collapse),
                          ),
                        ],
                      ),
                    ),
                    grow: false,
                    held: choices,
                  ),
                ),
                Align(
                  widthFactor: 1 - .3 * collapse,
                  child: PhoneTransport(
                    words.settingsPlay,
                    TransportMark.play,
                    resume,
                    mini: true,
                  ),
                ),
                gap(5 * (1 - collapse)),
              ],
            ),
          ),
        );

    if (portrait) {
      return HeldBar(
        held,
        inset: 12,
        row: row(picture: false),
        bar: (choices) => BarLift(
          expand: resume,
          child: GlassSurface.dock(child: row(choices: choices)),
        ),
        lifted: null,
        open: (_) => resume(),
        choose: (_) {},
      );
    }
    return Builder(
      builder: (bar) => BarLift(
        expand: resume,
        child: GlassSurface(
          child: row(choices: () => unawaited(held.menu(bar))),
        ),
      ),
    );
  }
}

class _Words extends StatelessWidget {
  const _Words(this.name, this.line, this.size);
  final String name, line;
  final double size;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Flexible(
        child: text(
          name,
          size,
          weight: FontWeight.w600,
          lines: 1,
          height: 1.15,
          tracking: -.32,
        ),
      ),
      if (line.isNotEmpty && MediaQuery.textScalerOf(context).scale(1) < 1.35)
        Flexible(
          child: text(
            line,
            14,
            lines: 1,
            height: 1.16,
            color: GlassSurface.quiet(context, Tones.of(context).coverCaption),
            phone: PhoneText.note,
          ),
        ),
    ],
  );
}
