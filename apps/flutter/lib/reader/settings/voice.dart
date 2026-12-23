import 'package:material_ui/material_ui.dart';

import '../account_preferences.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'heading.dart';
import 'reading_aloud.dart';
import 'talk.dart';

class VoiceSettings extends StatelessWidget {
  const VoiceSettings(this.session, {required this.asks, super.key});
  final LibrarySession session;
  final bool asks;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final personal = asks && !session.api.isDisplay;
    final content = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (personal && !displayOf(context).couch) TalkSettings(session),
        ReadingAloud(asks: asks),
      ],
    );
    if (personal) return SyncedPreferences(session, voice: content);
    return PreferencePage(
      asks ? w.settingsSectionVoiceAsk : w.settingsSectionVoice,
      SingleChildScrollView(padding: const EdgeInsets.all(16), child: content),
    );
  }
}
