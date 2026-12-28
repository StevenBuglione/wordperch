import 'package:flutter/widgets.dart';

import '../data/device_storage.dart';
import '../data/native_settings.dart'
    if (dart.library.js_interop) '../data/web_settings.dart'
    as host;
import '../speech/online.dart';
import 'note_history.dart';

Future<bool> askOnlineSpeech(
  BuildContext context,
  String reader,
  OnlineUse use,
) async {
  final key = 'speech.online.${use.name}.$reader';
  final kept = DeviceStorage.ephemeral;
  final read = kept?.read ?? host.read, write = kept?.write ?? host.write;
  if ((await read([key]))[key] == 'yes') return true;
  if (!context.mounted) return false;
  final agreed = await confirmNote(
    context,
    (w) => switch (use) {
      OnlineUse.voice => w.onlineVoiceTitle,
      OnlineUse.dictation => w.onlineDictationTitle,
    },
    (w) => switch (use) {
      OnlineUse.voice => w.onlineVoiceNote,
      OnlineUse.dictation => w.onlineDictationNote,
    },
    (w) => w.onlineAgree,
    destructive: false,
    cancel: (w) => w.onlineNotNow,
  );
  if (agreed) await write({key: 'yes'});
  return agreed;
}
