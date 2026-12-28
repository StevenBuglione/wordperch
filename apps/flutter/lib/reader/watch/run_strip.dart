import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../reading_time.dart';
import '../shelf_player.dart';
import '../sound_room.dart';
import 'film_dock.dart';
import 'film_run.dart';
import 'film_seat.dart';
import 'held_film.dart';
import 'words.dart';

class RunStrip extends ShelfPlayer {
  const RunStrip(this.run, this.doors, {this.collapse = 0, super.key});
  final FilmRun run;
  final FilmDoors doors;
  final double collapse;

  @override
  Widget atCollapse(double fraction) =>
      RunStrip(run, doors, collapse: fraction, key: key);

  static String lineOf(ReaderStrings words, Watching watching) {
    if (watching.nextIn case final left? when watching.next != null) {
      return words.watchNextIn(left);
    }
    final left = switch (watching.length) {
      final length? when length > watching.at => timeLeft(
        words,
        filmTime(words, (length - watching.at).inMilliseconds),
      ),
      _ => null,
    };
    return [?watching.card?.within?.short(words), ?left].join(' · ');
  }

  @override
  Widget build(BuildContext context) => SoundControl(
    child: ListenableBuilder(
      listenable: run.watching,
      builder: (context, _) => _bar(context, run.watching),
    ),
  );

  Widget _bar(BuildContext context, Watching watching) {
    final words = context.words;
    final VideoCard? card = watching.over
        ? watching.next ?? watching.card
        : watching.card;
    if (card == null) return const SizedBox.shrink();
    final name = filmName(words, card), line = lineOf(words, watching);
    final runs = watching.playing || watching.state == FilmState.waiting;
    void open() {
      Haptics.press();
      doors.resume();
    }

    return FilmDock(
      run.session.filmSeats,
      HeldFilm(run.session.films, card, words, doors, line: line, run: run),
      spoken: [words.watchOpenPlayer, name, line].join(', '),
      open: open,
      picture: (size) => FilmLive(run, card, size),
      collapse: collapse,
      ends: [
        Align(
          widthFactor: 1 - .3 * collapse,
          child: PhoneTransport(
            runs ? words.readerPlaybackPause : words.settingsPlay,
            runs ? TransportMark.pause : TransportMark.play,
            () {
              Haptics.press();
              unawaited(run.toggle());
            },
            mini: true,
          ),
        ),
        ExcludeSemantics(
          excluding: collapse > .5,
          child: _close(context, words),
        ),
      ],
    );
  }

  Widget _close(BuildContext context, ReaderStrings words) => ClipRect(
    child: Align(
      alignment: AlignmentDirectional.centerStart,
      widthFactor: 1 - collapse,
      child: Press(
        words.commonClose,
        () {
          Haptics.press();
          unawaited(run.close());
        },
        SizedBox(
          width: 42,
          height: 48,
          child: Center(
            child: WpGlyph(
              Icons.close,
              size: 21,
              color: Tones.of(context).ink.withValues(alpha: 1 - collapse),
            ),
          ),
        ),
      ),
    ),
  );
}
