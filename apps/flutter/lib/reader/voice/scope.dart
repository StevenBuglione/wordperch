import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/voice_agents.dart';
import '../library_session.dart';
import 'audio.dart';
import 'conversation.dart';
import 'deeds.dart';
import 'native_audio.dart' if (dart.library.js_interop) 'browser_audio.dart';

class VoiceScope extends InheritedWidget {
  const VoiceScope(
    this.create, {
    super.key,
    required super.child,
    this.bookAction,
    this.audio,
  });
  final VoidCallback? Function(BuildContext, LibrarySession, CatalogBook)?
  bookAction;
  final Conversation Function(VoiceAgentInfo, VoiceDeeds?) create;
  final VoiceAudio Function()? audio;
  @override
  bool updateShouldNotify(VoiceScope old) =>
      old.create != create ||
      old.bookAction != bookAction ||
      old.audio != audio;
}

VoiceAudio voiceAudio(BuildContext context) =>
    context.getInheritedWidgetOfExactType<VoiceScope>()?.audio?.call() ??
    DeviceAudio();
