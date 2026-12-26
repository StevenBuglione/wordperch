import 'package:material_ui/material_ui.dart';

import '../../../data/reading_settings.dart' show ReadingWay;
import '../../../domain/narration.dart';
import '../../i18n/language.dart';
import '../../tv_controls.dart';
import '../panel.dart';

String speedSaid(ReaderStrings words, num speed) => speed is double
    ? '${speed.toStringAsFixed(1)}×'
    : words.settingsWordsAMinute(speed);

Future<void> showTvSpeeds(BuildContext context, TvControls tv) async {
  final now = tv.speed;
  final all = <num>[
    ...tv.way == ReadingWay.listen ? listenRates : tv.r.look.speeds,
  ];
  if (now == null || all.isEmpty) return;
  final near = all.reduce((a, b) => (a - now).abs() <= (b - now).abs() ? a : b);
  final chosen = await showTvPanel<num>(
    context,
    (context) => TvPanel(
      context.words.settingsSpeed,
      ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
        children: [
          for (final speed in all)
            TvLine(
              speedSaid(context.words, speed),
              icon: speed == near ? Icons.check : null,
              inset: speed == near ? 0 : 52,
              first: speed == near,
              run: () => Navigator.pop(context, speed),
            ),
        ],
      ),
    ),
    dims: false,
  );
  if (chosen != null) tv.setSpeed(chosen);
}
