import 'package:material_ui/material_ui.dart';

import '../../../data/reading_settings.dart' show ReadingWay;
import '../../../domain/narration.dart';
import '../../../ui/glass_menu.dart';
import '../../i18n/language.dart';
import '../../tv_controls.dart';

String speedSaid(ReaderStrings words, num speed) => speed is double
    ? words.figures('${speed.toStringAsFixed(1)}×')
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
  BuildContext button,
  String title,
  List<T> all,
  T now,
  String Function(T) said,
) => showGlassMenu<T>(
  button,
  dismiss: button.words.commonClose,
  origin: AlignmentDirectional.bottomEnd,
  width: 460,
  heading: title,
  beside: true,
  items: [
    for (final one in all)
      GlassMenuItem(one, said(one), null, checked: one == now),
  ],
);
