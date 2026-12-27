import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/cover_tint.dart';
import '../../../ui/faded_glass.dart';
import '../../../ui/haptics.dart';
import '../../../ui/settling_text.dart';
import '../../../ui/stage/look.dart';
import '../../i18n/language.dart';
import '../../thinking/aloud.dart';
import '../../voice/live.dart';
import '../seats.dart';
import '../talk.dart';
import 'scene.dart';

typedef LiveRoom = ({
  double top,
  double bottom,
  Animation<double> shown,
  CoverTint tint,
  ImageProvider? cover,
  LiveSeats seats,
  Rect words,
});

class LiveArea extends StatelessWidget {
  const LiveArea(this.talk, this.room, {super.key});
  final LiveTalk talk;
  final LiveRoom room;

  @override
  Widget build(BuildContext context) {
    final run = talk.stage;
    final drawn = run.show.moments.isEmpty && run.show.live?.kind == 'Edge';
    final from = room.seats.orb.center;
    final stops = talk.phase == LivePhase.speaking && !talk.takesTurns;
    void stop() {
      Haptics.press();
      talk.interrupt();
    }

    return Stack(
      fit: StackFit.expand,
      children: [
        Positioned(
          left: room.words.left,
          top: room.words.top,
          width: room.words.width,
          child: IgnorePointer(
            ignoring: run.opened || run.thinking == null,
            child: BesideGlass(
              FadeTransition(
                opacity: room.shown,
                child: AnimatedOpacity(
                  opacity: run.opened || talk.problem != null ? 0 : 1,
                  duration: motion(context, run.opened ? 110 : 240),
                  child: MediaQuery.withClampedTextScaling(
                    maxScaleFactor: room.seats.textLimit,
                    child: Builder(builder: _first),
                  ),
                ),
              ),
            ),
          ),
        ),
        Positioned.fill(
          left: room.seats.inset,
          right: room.seats.inset,
          top: room.top,
          bottom: room.bottom,
          child: IgnorePointer(
            ignoring: !run.opened,
            child: Semantics(
              container: true,
              explicitChildNodes: true,
              button: stops,
              label: stops ? context.words.composerInterrupt : null,
              onTap: stops ? stop : null,
              child: GestureDetector(
                behavior: HitTestBehavior.translucent,
                excludeFromSemantics: true,
                onTap: () {
                  FocusScope.of(context).unfocus();
                  if (stops) stop();
                },
                child: FadedGlass.over(
                  room.shown,
                  FadedGlass.towards(
                    run.opened ? 1 : 0,
                    duration: drawn ? Duration.zero : motion(context, 620),
                    curve: const Interval(.42, 1, curve: Curves.easeOut),
                    child: LiveScene(
                      run: run,
                      look: StageLook.from(Tones.of(context), room.tint),
                      captions: talk.captions,
                      open: (source) => unawaited(talk.readSource(source)),
                      cover: room.cover,
                      over: room.top,
                      under: room.bottom,
                      book: Rect.fromCenter(
                        center: from.translate(-room.seats.inset, -room.top),
                        width: 150,
                        height: 217,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _first(BuildContext context) {
    final asked = talk.stage.reader?.text ?? '';
    final title = talk.desk.bookTitle;
    final style = type(
      28,
      weight: FontWeight.w600,
      color: Tones.of(context).ink,
      height: 1.2,
      tracking: -.75,
      optical: true,
    );
    final thinking = talk.stage.thinking;
    if (asked.isNotEmpty || thinking != null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (asked.isNotEmpty) SettlingText(asked, style: style),
          if (thinking != null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: SpokenThinkingLine(
                thinking,
                open: false,
                toggle: talk.stage.watch,
              ),
            ),
        ],
      );
    }
    return Text(
      title == null
          ? context.words.composerAskAnything
          : context.words.composerAskAbout(title),
      textAlign: TextAlign.center,
      style: style,
    );
  }
}
