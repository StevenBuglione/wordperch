import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/watching.dart';
import '../../ui/adaptive.dart';
import '../../ui/haptics.dart';
import '../composer/sound_capsule.dart';
import '../i18n/language.dart';
import 'film_run.dart';
import 'film_seat.dart';
import 'open.dart';
import 'words.dart';

class FilmCapsule extends StatelessWidget {
  const FilmCapsule(this.run, {super.key});
  final FilmRun run;

  static bool due(BuildContext context) =>
      MediaQuery.viewInsetsOf(context).bottom > 0 || displayOf(context).short;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: run.watching,
    builder: (context, _) {
      final words = context.words, watching = run.watching;
      final card = watching.over
          ? watching.next ?? watching.card
          : watching.card;
      if (card == null) return const SizedBox.shrink();
      final runs = watching.playing || watching.state == FilmState.waiting;
      return SoundCapsule(
        label: '${words.watchOpenPlayer}, ${filmName(words, card)}',
        open: () {
          Haptics.press();
          unawaited(openRun(context, run.session, run));
        },
        picture: FilmStill(run.session.films, card, FilmFrame.tall(26)),
        before: 10,
        runs: runs,
        press: runs ? words.readerPlaybackPause : words.settingsPlay,
        turn: () {
          Haptics.press();
          unawaited(run.toggle());
        },
      );
    },
  );
}
