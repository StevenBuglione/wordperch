import 'package:material_ui/material_ui.dart';

import '../../data/voice_agents.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'deeds.dart';
import 'status.dart';

export 'scope.dart' show VoiceScope;

Future<VoiceDesk?> openVoices(LibrarySession session) async {
  if (session.offline || session.api.isDisplay || !session.reader.canAsk) {
    return null;
  }
  return VoiceDesk.open(session.api, session.reader.id);
}

Future<void> afterTalk(BuildContext context, VoiceDeeds deeds) async {
  if (deeds.readsOn) {
    deeds.readsOn = false;
    await deeds.hands.play();
  }
  await deeds.settled;
  if (!context.mounted) return;
  final w = context.words;
  final deed = deeds.latest;
  final offer = switch (deed) {
    VoiceDeed(undoable: true) => (label: w.voiceUndo, tap: deeds.undo),
    VoiceDeed(state: DeedState.unknown) => (
      label: w.voiceCheck,
      tap: deeds.checkAgain,
    ),
    _ when deeds.wayBack != null => (label: w.voiceBackHere, tap: deeds.goBack),
    _ => null,
  };
  if (offer == null) return;
  final line = deed?.said(w) ?? '';
  toast(
    context,
    line.isEmpty ? w.voiceMoved : line,
    action: (
      label: offer.label,
      tap: () async {
        await offer.tap();
        if (context.mounted) await afterTalk(context, deeds);
      },
    ),
  );
}
