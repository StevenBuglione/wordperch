import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelf_player.dart';
import 'film_dock.dart';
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
    final words = context.words;
    final name = filmName(words, card), line = filmLine(words, card);
    void resume() {
      Haptics.press();
      doors.resume();
    }

    return FilmDock(
      session.filmSeats,
      HeldFilm(session.films, card, words, doors, line: line),
      spoken: [words.watchResumeWhich(name), line].join(', '),
      open: () {
        Haptics.press();
        doors.open();
      },
      picture: (size) => FilmStill(session.films, card, size),
      collapse: collapse,
      ends: [
        Align(
          widthFactor: 1 - .3 * collapse,
          child: PhoneTransport(
            words.settingsPlay,
            TransportMark.play,
            resume,
            mini: true,
          ),
        ),
      ],
    );
  }
}
