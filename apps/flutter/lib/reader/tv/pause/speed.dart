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
  final chosen = await showTvChoice(
    context,
    context.words.settingsSpeed,
    all,
    near,
    (speed) => speedSaid(context.words, speed),
  );
  if (chosen != null) tv.setSpeed(chosen);
}

Future<T?> showTvChoice<T>(
  BuildContext context,
  String title,
  List<T> all,
  T now,
  String Function(T) said,
) => showTvPanel<T>(
  context,
  (context) => TvPanel(
    title,
    ListView(
      shrinkWrap: true,
      padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
      children: [
        for (final one in all)
          TvLine(
            said(one),
            icon: one == now ? Icons.check : null,
            inset: one == now ? 0 : 52,
            first: one == now,
            run: () => Navigator.pop(context, one),
          ),
      ],
    ),
  ),
  dims: false,
);
