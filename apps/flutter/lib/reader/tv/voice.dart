import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../listen_controller.dart';
import '../listen_options.dart' show sleepLabel;
import '../listening/heard_book.dart';
import '../tv_controls.dart';
import '../voice_choices.dart';
import 'panel.dart';

TvLine tvSpeed(ReaderStrings w, TvControls tv, {bool first = false}) => TvLine(
  w.readerListenSpeed,
  first: first,
  value: switch (tv.speed) {
    final double rate => w.figures('${rate.toStringAsFixed(1)}×'),
    final speed => w.readerWpm(speed),
  },
  less: tv.slower,
  more: tv.faster,
  run: null,
);

Future<void> showTvVoice(BuildContext context, TvControls tv, String title) =>
    showTvPanel<void>(context, (_) => _TvVoice(tv, title));

class _TvVoice extends StatelessWidget {
  const _TvVoice(this.tv, this.title);
  final TvControls tv;
  final String title;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: tv,
    builder: (context, _) {
      final w = context.words, player = tv.voice;
      return TvPanel(
        w.readerThemesSettings,
        ListView(
          shrinkWrap: true,
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
          children: [
            tvSpeed(w, tv, first: true),
            if (player != null) ...[
              tvVoiceLine(context, player, title),
              tvSleepLine(w, player),
            ],
          ],
        ),
      );
    },
  );
}

TvLine tvVoiceLine(
  BuildContext context,
  ListenController player,
  String title,
) => TvLine(
  context.words.readerListenVoice,
  icon: Icons.record_voice_over_outlined,
  run: () => unawaited(
    showTvPanel<void>(
      context,
      (context) => TvPanel(
        context.words.readerListenVoice,
        SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(36, 0, 36, 36),
          child: VoiceChoices(player, title),
        ),
      ),
      dims: false,
    ),
  ),
);

TvLine tvSleepLine(ReaderStrings w, HeardBook player) {
  final all = player.timers;
  final at = all.indexOf(player.sleep);
  void to(int by) => player.setTimer(all[(at + by) % all.length]);
  return TvLine(
    w.readerListenSleepTimer,
    icon: Icons.bedtime_outlined,
    value: sleepLabel(player.sleep, w),
    less: () => to(-1),
    more: () => to(1),
    run: null,
  );
}
