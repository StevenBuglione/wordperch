import 'dart:async';
import 'dart:typed_data';

import '../domain/recording.dart';
import '../speech/music_output.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'decode.dart';
import 'music_shelf.dart';
import 'track_stream.dart';
import 'which_reading.dart';

typedef PlaceKept = ({bool saved, AudiobookPlace? place, int? began});
typedef EarlierPlace = ({
  RecordedPlace place,
  int revision,
  WhichReading reading,
});

class AudiobookShelf {
  AudiobookShelf(this.api, this.reader);
  final Api api;
  final String reader;
  ApiCalls get _calls => ApiCalls(api);

  Future<AudiobookList> list({int offset = 0, int limit = 60}) =>
      _calls.getAudiobooks(offset: offset, limit: limit);
  final _began = <String, int?>{};
  int? began(String id) => _began[id];
  void learnBegan(String id, int? began) => _began[id] = began;

  Future<AudiobookDetails> details(String id) async {
    final reply = await api.call(
      Operation.getAudiobook,
      path: {'audiobook': id},
    );
    learnBegan(id, reply.began);
    return reply.decode(AudiobookDetails.fromJson);
  }

  Future<EarlierPlace?> earlier(AudiobookDetails now) async => null;
  Future<void> leaveEarlier(String id, AudiobookPlace? there) async {}

  static const _least = 64, _most = 1024;
  Future<Uint8List?> cover(String id, int size) async {
    try {
      final reply = await _calls.getAudiobookCover(
        audiobook: id,
        size: size.clamp(_least, _most),
      );
      return reply.bytes.isEmpty ? null : reply.bytes;
    } on ApiFailure catch (_) {
      return null;
    }
  }

  Future<AudiobookPlace?> place(String id) async {
    final reply = await api.call(
      Operation.getAudiobookPlace,
      path: {'audiobook': id},
    );
    learnBegan(id, reply.began);
    return reply.status == 204 ? null : reply.decode(AudiobookPlace.fromJson);
  }

  late final Future<String?> _device = _named();
  Future<String?> _named() async {
    final name = (await api.device)?['X-WordPerch-Device-Name'];
    return name == null ? null : Uri.decodeComponent(name);
  }

  Future<PlaceKept> keep(
    String id, {
    required String version,
    required RecordedPlace place,
    required int revision,
    required String key,
    WhichReading reading = anyReading,
  }) async {
    if (api.isDisplay) {
      final answer = await api.call(
        Operation.displaySaveAudiobookPlace,
        path: {'audiobook': id},
        reading: reading,
        body: DisplayAudiobookPlaceSave(
          version: version,
          part: place.part,
          atMs: place.at,
          expectedRevision: revision == 0 ? null : revision,
        ).toJson(),
      );
      learnBegan(id, answer.began);
      final reply = answer.decode(DisplayAudiobookPlaceSaved.fromJson);
      return (saved: reply.saved, place: reply.place, began: answer.began);
    }
    final reply = await api.call(
      Operation.saveAudiobookPlace,
      path: {'audiobook': id},
      reader: reader,
      idempotencyKey: key,
      revision: revision,
      reading: reading,
      allow: {412},
      body: AudiobookPlaceSave(
        version: version,
        part: place.part,
        atMs: place.at,
        device: await _device,
      ).toJson(),
    );
    learnBegan(id, reply.began);
    return reply.status == 412
        ? (
            saved: false,
            place: reply.decode(StaleAudiobookPlace.fromJson).current,
            began: reply.began,
          )
        : (
            saved: true,
            place: reply.decode(AudiobookPlace.fromJson),
            began: reply.began,
          );
  }

  Future<TrackPart> part(String id, int part, int from, int to) async =>
      trackPart(
        await api.call(
          Operation.getAudiobookPart,
          path: {'audiobook': id, 'part': '$part'},
          span: (from: from, to: to),
        ),
        from,
      );

  MusicSound sound(String id, int part, String version) =>
      AudiobookFile(this, id, part);

  Uri address(String id, int part) => api.address(
    Operation.getAudiobookPart,
    path: {'audiobook': id, 'part': '$part'},
  );
}

class AudiobookFile implements MusicSound {
  AudiobookFile(this._shelf, this._id, this._part);
  final AudiobookShelf _shelf;
  final String _id;
  final int _part;
  late final _stream = TrackStream(
    (from, to) => _shelf.part(_id, _part, from, to),
  );

  @override
  Uri get address => _shelf.address(_id, _part);
  @override
  Future<({int length, String type})> open() async {
    await _stream.open();
    return (length: _stream.length, type: _stream.type);
  }

  @override
  Future<Uint8List> read(int from, int count) => _stream.read(from, count);
  @override
  void close() => _stream.close();
}

class AudiobookJournal {
  AudiobookJournal(
    this.shelf,
    this.id,
    this.version,
    AudiobookPlace? saved, {
    EarlierPlace? earlier,
  }) : revision = earlier?.revision ?? saved?.revision ?? 0,
       reading = earlier?.reading ?? (known: shelf.began(id), begins: false),
       base = earlier?.place ?? (saved == null ? null : at(saved)) {
    if (earlier != null) meet(saved, earlier.place);
  }
  final AudiobookShelf shelf;
  final String id;
  String version;
  int revision;
  WhichReading reading;
  AudiobookPlace? ahead;
  RecordedPlace? base;
  bool Function(RecordedPlace place)? finishes;
  ({RecordedPlace place, String key, bool begins})? _attempt;
  Future<void> _queue = Future.value();
  static const _tries = 5;

  static RecordedPlace at(AudiobookPlace place) =>
      (part: place.part, at: place.atMs);
  static RecordedPlace? placed(AudiobookPlace? place) =>
      place == null ? null : at(place);

  static const _beginning = AudiobookPlace(
    part: 0,
    atMs: 0,
    revision: 0,
    savedAt: 0,
  );

  bool get begun => reading.isOver(shelf.began(id), revision: revision);
  void begin() => reading = reading.begun;

  Future<bool> save(RecordedPlace place) {
    final begins = reading.begins;
    final result = _queue.then((_) => _save(place, begins: begins));
    _queue = result.then<void>((_) {}, onError: (Object _) {});
    return result;
  }

  Future<bool> _save(RecordedPlace place, {required bool begins}) async {
    for (var i = 0; i < _tries; i++) {
      if (ahead != null) return false;
      final attempt = _attempt ??= (
        place: place,
        key: operationId(),
        begins: begins && reading.begins,
      );
      final PlaceKept kept;
      try {
        kept = await shelf.keep(
          id,
          version: version,
          place: attempt.place,
          revision: revision,
          key: attempt.key,
          reading: (known: reading.known, begins: attempt.begins),
        );
      } on ApiFailure catch (failure) {
        if (!failure.unavailable) _attempt = null;
        rethrow;
      }
      _attempt = null;
      final there = kept.place;
      final arrived = kept.saved || there != null && at(there) == attempt.place;
      if (!arrived && meet(there, place)) return false;
      revision = there?.revision ?? 0;
      if (arrived) {
        base = attempt.place;
        reading = (
          known: kept.began ?? reading.known,
          begins: reading.begins && !attempt.begins,
        );
      }
      final follows = begins && reading.begins;
      if (arrived && attempt.place == place && !follows) return true;
    }
    throw const ApiFailure(412, 'checkpoint_changed');
  }

  bool meet(AudiobookPlace? there, RecordedPlace here) {
    if (begun) {
      ahead = there ?? _beginning;
      return true;
    }
    if (there == null ||
        reading.begins ||
        there.revision <= revision ||
        !Recording.beyond(at(there), here) && !_startedAgain) {
      return false;
    }
    ahead = there;
    return true;
  }

  bool get _startedAgain => switch (base) {
    final last? => finishes?.call(last) ?? false,
    null => false,
  };

  void settle({int? at}) {
    revision = at ?? ahead?.revision ?? revision;
    reading = reading.joining(shelf.began(id));
    base = null;
    ahead = null;
    _attempt = null;
  }
}

int? sameFile(List<AudiobookPart> old, int part, List<AudiobookPart> now) {
  final had = old.elementAtOrNull(part);
  if (had == null) return null;
  bool alike(AudiobookPart other) =>
      other.bytes == had.bytes &&
      other.lengthMs == had.lengthMs &&
      other.mediaType == had.mediaType;
  final found = [
    for (final (i, other) in now.indexed)
      if (alike(other)) i,
  ];
  return found.length == 1 && old.where(alike).length == 1
      ? found.single
      : null;
}

Recording recordingOf(AudiobookDetails book) => Recording(
  [for (final part in book.parts) part.lengthMs],
  [
    for (final chapter in book.chapters)
      (
        title: chapter.title,
        part: chapter.part,
        start: chapter.startMs,
        end: chapter.endMs,
      ),
  ],
);
