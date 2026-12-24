import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up_words.dart';
import '../../ui/glass_menu.dart';

Future<void> chooseTalk(
  BuildContext anchor, {
  required VoidCallback talk,
  required VoidCallback tryFirst,
  AlignmentDirectional origin = AlignmentDirectional.bottomEnd,
}) async {
  const words = CatchUpWords();
  final run = await showGlassMenu<VoidCallback>(
    anchor,
    dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
    origin: origin,
    items: [
      GlassMenuItem(talk, words.talk, Icons.graphic_eq),
      GlassMenuItem(tryFirst, words.tryFirst, Icons.record_voice_over_outlined),
    ],
  );
  run?.call();
}
