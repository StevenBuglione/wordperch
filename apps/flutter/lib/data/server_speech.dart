import 'dart:async';
import 'dart:typed_data';

import '../domain/server_voice.dart';
import 'api.dart';
import 'discovery.dart' show items;

class ServerSpeaker {
  ServerSpeaker.from(Json value)
    : id = value['id'] as String,
      name = value['name'] as String,
      destination = value['destination'] as String,
      kept = value['kept'] as String?,
      paidBy = value['paidBy'] as String? ?? '',
      allowed = value['allowed'] == true;
  final String id, name, destination, paidBy;
  final String? kept;
  final bool allowed;
}

typedef SpokenAudio = ({Uint8List audio, String type});

class ServerSpeech {
  const ServerSpeech(this.api);
  final Api api;
  static const _longest = 24 * 1024 * 1024;

  bool get canAgree => !api.isDisplay;

  List<ServerSpeaker> _listed(Json value) =>
      items(value, 'speakers').map(ServerSpeaker.from).toList();

  Future<List<ServerSpeaker>> speakers() async {
    try {
      return _listed(await api.get(Operation.getMeSpeech));
    } on ApiFailure catch (e) {
      if (e.status == 404) return const [];
      rethrow;
    }
  }

  Future<List<ServerSpeaker>> agree(
    ServerSpeaker speaker, {
    required bool allowed,
  }) async => _listed(
    await api.get(
      Operation.setMeSpeechSpeaker,
      path: {'speaker': speaker.id},
      body: {'allowed': allowed, 'destination': speaker.destination},
    ),
  );

  Future<List<({String id, String name, String? language})>> voices(
    String speaker,
  ) async => [
    for (final voice in items(
      await api.get(Operation.getMeSpeechVoices, path: {'speaker': speaker}),
      'voices',
    ))
      (
        id: voice['id'] as String,
        name: voice['name'] as String,
        language: voice['language'] as String?,
      ),
  ];

  Future<SpokenAudio> read(
    Passage passage,
    Completer<void> cancellation,
  ) async {
    final reply = await api.call(
      Operation.readMeSpeech,
      path: {'speaker': passage.speaker},
      body: {
        'edition': passage.edition,
        'href': passage.href,
        'start': passage.start,
        'end': passage.end,
        'voice': passage.voice,
        'speedPercent': passage.speed,
      },
      cancellation: cancellation,
      requestTimeout: const Duration(seconds: 60),
      limit: _longest,
    );
    return (audio: reply.bytes, type: reply.type ?? 'audio/mpeg');
  }
}
