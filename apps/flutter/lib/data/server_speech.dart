import 'dart:async';

import '../domain/server_voice.dart';
import '../domain/timed_reading.dart';
import 'api.dart';
import 'discovery.dart' show items;

class ServerSpeaker {
  ServerSpeaker.from(Json value)
    : id = value['id'] as String,
      name = value['name'] as String,
      destination = value['destination'] as String,
      kept = value['kept'] as String?,
      paidBy = value['paidBy'] as String? ?? '',
      allowed = value['allowed'] == true,
      notOnThisTv = value['notOnThisTv'] == true;
  final String id, name, destination, paidBy;
  final String? kept;
  final bool allowed, notOnThisTv;
}

class ServerSpeech {
  ServerSpeech(this.api);
  final Api api;
  bool _tellsNoTimes = false;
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
    if (_tellsNoTimes) return _plain(passage, cancellation);
    try {
      final reply = await _ask(
        Operation.readSpeechWithTimes,
        passage,
        cancellation,
      );
      return timedReading(reply.bytes, reply.type) ??
          (throw const ApiFailure(502, 'invalid_response'));
    } on ApiFailure catch (failure) {
      if (failure.status != 404 && failure.status != 405) rethrow;
    }
    final plain = await _plain(passage, cancellation);
    _tellsNoTimes = true;
    return plain;
  }

  Future<SpokenAudio> _plain(
    Passage passage,
    Completer<void> cancellation,
  ) async {
    final reply = await _ask(Operation.readMeSpeech, passage, cancellation);
    return (
      audio: reply.bytes,
      type: reply.type ?? 'audio/mpeg',
      words: const <SpokenWord>[],
    );
  }

  Future<Reply> _ask(
    Operation operation,
    Passage passage,
    Completer<void> cancellation,
  ) => api.call(
    operation,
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
}
