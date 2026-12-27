import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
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
      return GlassSurface(
        child: SizedBox(
          height: 46,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Press(
                '${words.watchOpenPlayer}, ${filmName(words, card)}',
                () {
                  Haptics.press();
                  unawaited(openRun(context, run.session, run));
                },
                Padding(
                  padding: const EdgeInsetsDirectional.only(start: 10, end: 1),
                  child: SizedBox(
                    height: 46,
                    child: Center(
                      child: FilmStill(
                        run.session.films,
                        card,
                        FilmFrame.tall(26),
                      ),
                    ),
                  ),
                ),
                grow: false,
              ),
              SizedBox(
                width: 42,
                child: OverflowBox(
                  maxWidth: 48,
                  child: PhoneTransport(
                    runs ? words.readerPlaybackPause : words.settingsPlay,
                    runs ? TransportMark.pause : TransportMark.play,
                    () {
                      Haptics.press();
                      unawaited(run.toggle());
                    },
                    mini: true,
                    size: 19,
                  ),
                ),
              ),
            ],
          ),
        ),
      );
    },
  );
}
