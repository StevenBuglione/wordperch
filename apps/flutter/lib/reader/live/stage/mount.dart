import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/cover_tint.dart';
import '../../../ui/haptics.dart';
import '../../../ui/settling_text.dart';
import '../../../ui/stage/look.dart';
import '../../i18n/language.dart';
import '../../thinking/aloud.dart';
import '../../voice/live.dart';
import '../talk.dart';
import 'scene.dart';

typedef LiveRoom = ({
  double top,
  double bottom,
  double shown,
  CoverTint tint,
  ImageProvider? cover,
  Rect orb,
});

class LiveArea extends StatelessWidget {
  const LiveArea(this.talk, this.room, {super.key});
  final LiveTalk talk;
  final LiveRoom room;

  @override
  Widget build(BuildContext context) {
    final run = talk.stage;
    final drawn = run.show.moments.isEmpty && run.show.live?.kind == 'Edge';
    final from = room.orb.center;
    return Stack(
      fit: StackFit.expand,
      children: [
        Positioned(
          left: StageLook.margin,
          right: StageLook.margin,
          top: room.orb.bottom + 34,
          child: IgnorePointer(
            ignoring: run.opened || run.thinking == null,
            child: Opacity(
              opacity: room.shown,
              child: AnimatedOpacity(
                opacity: run.opened || talk.problem != null ? 0 : 1,
                duration: motion(context, run.opened ? 110 : 240),
                child: _first(context),
              ),
            ),
          ),
        ),
        Positioned.fill(
          top: room.top,
          bottom: room.bottom,
          child: IgnorePointer(
            ignoring: !run.opened,
            child: GestureDetector(
              behavior: HitTestBehavior.translucent,
              onTap: () {
                FocusScope.of(context).unfocus();
                if (talk.phase != LivePhase.speaking || talk.takesTurns) return;
                Haptics.press();
                talk.interrupt();
              },
              child: Opacity(
                opacity: room.shown,
                child: AnimatedOpacity(
                  opacity: run.opened ? 1 : 0,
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
                      center: from.translate(0, -room.top),
                      width: 150,
                      height: 217,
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
    if (asked.isNotEmpty) {
      final thinking = talk.stage.thinking;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SettlingText(asked, style: style),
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
