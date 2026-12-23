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
import '../reader/voice/deeds.dart';
import '../reader/voice/panel.dart';
import '../reader/voice/phone_talk.dart';
import 'page_voice.dart';
import 'sample_chapter.dart';

VoidCallback? sampleBookTalk(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
) {
  if (book.id != 'test') return null;
  return () async {
    FocusManager.instance.primaryFocus?.unfocus();
    final talk = sampleConversation(
      voiceNamed('Studio · simulated audio'),
      null,
    );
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

Conversation sampleConversation(
  VoiceAgentInfo agent,
  VoiceDeeds? deeds, [
  VoiceAudio? audio,
]) => Conversation(
  () async => _Voice(acts: deeds != null),
  audio ?? SampleAudio(),
  agent,
  simulated: true,
  deeds: deeds,
);

class SampleAudio implements VoiceAudio {
  @override
  int get delay => 0;
  Timer? _playing;
  @override
  Future<Microphone> hear(void Function(Uint8List) chunk, {Lost? lost}) async =>
      const MicrophoneOpen();
  @override
  void chime(Uint8List pcm, {void Function()? over}) => over?.call();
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
  Future<void> release([Uint8List? last]) async => _playing?.cancel();
}

class _Voice implements VoiceWire {
  _Voice({required this.acts});
  final bool acts;
  int _turns = 0;
  PageVoice? _page;
  String _href = '';
  int _offset = 0;
  final _frames = StreamController<Object>();
  final _pending = <Timer>[];
  @override
  Stream<Object> get frames => _frames.stream;
  void _cancel() {
    _page?.stop();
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

  void _tell(int ms, Json frame) => _pending.add(
    Timer(Duration(milliseconds: ms), () {
      if (!_frames.isClosed) _frames.add(jsonEncode(frame));
    }),
  );

  void _asked(int turn) {
    final id = 'studio-$turn';
    final here = {'href': _href, 'offset': _offset};
    final (words, frame) = switch (turn % 4) {
      1 => (
        'Note that the bridge is missing from her map.',
        {
          'type': 'question',
          'id': id,
          'action': 'note',
          'place': here,
          'words': 'The bridge is missing from her map.',
          'quote': riverLine,
        },
      ),
      2 => (
        'Go to chapter two.',
        {
          'type': 'action',
          'id': id,
          'action': 'chapter',
          'place': {'href': 'b', 'offset': 0},
        },
      ),
      3 => (
        'Bookmark this.',
        {
          'type': 'outcome',
          'id': id,
          'action': 'bookmark',
          'state': 'saved',
          'undo': true,
        },
      ),
      _ => ('Go to chapter nine.', {'type': 'unclear', 'reason': 'chapter'}),
    };
    _emit(1100, 'heard', words);
    _tell(1300, frame);
    _emit(1500, 'answer', 'One moment.');
  }

  @override
  void send(Object message) {
    if (message is! String) return;
    final sent = jsonDecode(message) as Json;
    final type = sent['type'];
    if (type == 'open' && sent['page'] is String) {
      _page = PageVoice((frame) {
        if (!_frames.isClosed) _frames.add(frame);
      });
    }
    if (_page case final page?) return page.send(sent);
    switch (type) {
      case 'open':
        _href = '${sent['href']}';
        _offset = sent['offset'] as int? ?? 0;
        _emit(240, 'connected');
      case 'place':
        _href = '${sent['href']}';
        _offset = sent['offset'] as int;
      case 'confirm':
        _tell(300, {
          'type': 'outcome',
          'id': sent['id'],
          'action': 'note',
          'state': sent['yes'] == true ? 'saved' : 'dismissed',
          'undo': sent['yes'] == true,
        });
      case 'performed':
        _tell(200, {
          'type': 'outcome',
          'id': sent['id'],
          'action': 'chapter',
          'state': sent['done'] == true ? 'done' : 'failed',
          'undo': sent['done'] == true,
          'place': {'href': sent['href'], 'offset': sent['offset']},
        });
      case 'listen' when acts && _turns++ > 0:
        _asked(_turns - 1);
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
