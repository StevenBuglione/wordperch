import 'package:material_ui/material_ui.dart';

import '../../data/voice_wire.dart' show VoicePurpose;
import '../../ui/glass_menu.dart';
import '../i18n/language.dart';

class ReturnTalk {
  const ReturnTalk(this.start, {required this.remembers});
  final ValueChanged<VoicePurpose> start;
  final bool remembers;
}

Future<void> chooseReturnTalk(
  BuildContext anchor,
  ValueChanged<VoicePurpose> talk, {
  AlignmentDirectional origin = AlignmentDirectional.bottomEnd,
}) async {
  final words = anchor.words;
  final run = await showGlassMenu<VoidCallback>(
    anchor,
    dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
    origin: origin,
    items: [
      GlassMenuItem(
        () => talk(VoicePurpose.catchUp),
        words.catchUpTalk,
        Icons.graphic_eq,
      ),
      GlassMenuItem(
        () => talk(VoicePurpose.remember),
        words.catchUpTryFirst,
        Icons.record_voice_over_outlined,
      ),
    ],
  );
  run?.call();
}
