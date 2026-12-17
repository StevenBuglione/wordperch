import 'dart:async';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../components.dart';
import '../library_session.dart';
import '../reading_session.dart';
import 'conversation.dart';
import 'native_audio.dart' if (dart.library.js_interop) 'browser_audio.dart';
import 'panel.dart';

Future<String?> voiceAccount(LibrarySession session) async {
  if (session.offline || session.api.isDisplay || !session.reader.canAsk) {
    return null;
  }
  try {
    final result = await session.api.get(
      Operation.getVoiceAvailability,
      reader: session.reader.id,
    );
    if (result['available'] == true && result['account'] is String) {
      return result['account'] as String;
    }
  } on Object {
    // The rest of reading stays available if Talk isn't offered.
  }
  return null;
}

Future<void> talkHere(
  BuildContext context,
  LibrarySession session,
  ReadingSession reader,
  String id,
  String title,
  String account,
) async {
  if (reader.text.isEmpty ||
      displayOf(context).couch ||
      session.api.isDisplay ||
      session.offline ||
      !session.reader.canAsk) {
    return;
  }
  final offset = (reader.visiblePage?.start ?? reader.offset).clamp(
    0,
    reader.text.length - 1,
  );
  if (reader.text.substring(offset).trim().isEmpty) return;
  reader.pause();
  final heading = '$title · Chapter ${reader.section + 1}';
  final talk = Conversation(
    session.api.openReaderVoice,
    DeviceAudio(),
    account,
  );
  try {
    unawaited(talk.start((bookId: id, href: reader.href, offset: offset)));
    await showPanel<void>(context, TalkPanel(talk, heading));
  } finally {
    talk.dispose();
  }
}
