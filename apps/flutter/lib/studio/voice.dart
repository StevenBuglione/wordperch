import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/voice_agents.dart';
import '../data/voice_wire.dart';
import '../reader/artwork.dart';
import '../reader/library_session.dart';
import '../reader/voice/audio.dart';
import '../reader/voice/conversation.dart';
import '../reader/voice/panel.dart';
import '../reader/voice/phone_talk.dart';
import 'sample_chapter.dart';

VoidCallback? sampleBookTalk(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
) {
  if (book.id != 'test') return null;
  return () async {
    FocusManager.instance.primaryFocus?.unfocus();
    final talk = sampleConversation(voiceNamed('Studio · simulated audio'));
    try {
      unawaited(talk.start((bookId: book.id, href: 'a', offset: 0)));
      await showPhoneTalk(
        context,
        session,
        book,
        TalkPanel(
          talk,
          book.title,
          jacket: BookCover(session, book, 50),
          excerpt: riverLine,
        ),
      );
    } finally {
      talk.dispose();
    }
  };
}

Conversation sampleConversation(VoiceAgentInfo agent) =>
    Conversation(() async => _Voice(), SampleAudio(), agent, simulated: true);

class SampleAudio implements VoiceAudio {
  Timer? _playing;
  @override
  Future<bool> hear(
    void Function(Uint8List) chunk, {
    void Function()? lost,
  }) async => true;
  @override
  void stopHearing() {}
  @override
  void play(Uint8List pcm, void Function() drained) {
    _playing?.cancel();
    _playing = Timer(Duration(milliseconds: pcm.length ~/ 48), drained);
  }

  @override
  void silence() => _playing?.cancel();
  @override
  void release() => _playing?.cancel();
}

class _Voice implements VoiceWire {
  final _frames = StreamController<Object>();
  final _pending = <Timer>[];
  @override
  Stream<Object> get frames => _frames.stream;
  void _cancel() {
    for (final timer in _pending) {
      timer.cancel();
    }
    _pending.clear();
  }

  @override
  void close() {
    _cancel();
    unawaited(_frames.close());
  }

  void _emit(int ms, String type, [String? text]) {
    _pending.add(
      Timer(Duration(milliseconds: ms), () {
        if (!_frames.isClosed) {
          _frames.add(
            jsonEncode({
              'type': type,
              if (text != null) ...{'text': text, 'final': true},
            }),
          );
        }
      }),
    );
  }

  @override
  void send(Object message) {
    if (message is! String) return;
    final type = (jsonDecode(message) as Json)['type'];
    switch (type) {
      case 'open':
        _emit(240, 'connected');
      case 'listen':
        _emit(1100, 'heard', 'What changed at the crossing?');
        _emit(
          2050,
          'answer',
          'The river is wider now. The missing bridge means the old map can no longer guide the way.',
        );
      case 'text':
        _emit(
          760,
          'answer',
          'Look at the bridge on the old map and compare it with the river in front of Mara.',
        );
      case 'cancel' || 'end':
        _cancel();
    }
  }
}
