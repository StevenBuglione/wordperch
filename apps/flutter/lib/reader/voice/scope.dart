import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/voice_agents.dart';
import '../../speech/live_voice.dart';
import '../library_session.dart';
import 'audio.dart';
import 'conversation.dart';
import 'deeds.dart';
import 'native_audio.dart' if (dart.library.js_interop) 'browser_audio.dart';

typedef MakeTalk =
    Conversation Function(VoiceAgentInfo, VoiceDeeds?, VoiceAudio audio);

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
  final MakeTalk create;
  final VoiceAudio Function()? audio;
  @override
  bool updateShouldNotify(VoiceScope old) =>
      old.create != create ||
      old.bookAction != bookAction ||
      old.audio != audio;
}

VoiceAudio voiceAudio(BuildContext context) => _OverMusic(
  context.getInheritedWidgetOfExactType<VoiceScope>()?.audio?.call() ??
      DeviceAudio(),
);

class _OverMusic implements VoiceAudio {
  _OverMusic(this._audio);
  final VoiceAudio _audio;
  final _finish = liveVoice.begin();

  @override
  int get delay => _audio.delay;
  @override
  Future<Microphone> hear(ValueChanged<Uint8List> chunk, {Lost? lost}) =>
      _audio.hear(chunk, lost: lost);
  @override
  void stopHearing() => _audio.stopHearing();
  @override
  void play(Uint8List pcm, VoidCallback drained) => _audio.play(pcm, drained);
  @override
  void chime(Uint8List pcm, {VoidCallback? over}) =>
      _audio.chime(pcm, over: over);
  @override
  void silence() => _audio.silence();
  @override
  Future<void> release([Uint8List? last]) =>
      _audio.release(last).whenComplete(_finish);
}
