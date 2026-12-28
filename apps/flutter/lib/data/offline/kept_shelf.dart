import 'dart:async';
import 'dart:typed_data';

import '../../domain/recording.dart';
import '../../domain/waiting_writes.dart';
import '../../speech/music_output.dart';
import '../api.dart';
import '../api/models.g.dart';
import '../audiobooks.dart';
import '../which_reading.dart';
import 'kept_recordings.dart';
import 'left_hearings.dart';

class KeptShelf extends AudiobookShelf {
  KeptShelf(
    super.api,
    super.reader,
    this.kept, {
    this.patience = const Duration(seconds: 4),
  });
  final KeptRecordings kept;
  final Duration patience;
  late final _left = LeftHearings(kept.store, kept.owner);
  final _refused = <String>{};
  bool refused(String id) => _refused.contains(id);

  Future<KeptRecording?> _whole(String id) async {
    try {
      return await kept.whole(id);
    } on Object catch (_) {
      return null;
    }
  }

  static Future<void> _quietly(Future<void> Function() keep) async {
    try {
      await keep();
    } on Object catch (_) {}
  }

  Future<AudiobookDetails> fresh(String id) => super.details(id);

  @override
  Future<AudiobookDetails> details(String id) async {
    final mine = await _whole(id);
    if (mine == null) return super.details(id);
    try {
      final now = await _asked(id, mine).timeout(patience);
      await _quietly(() => kept.learn(now, began: began(id)));
      return now;
    } on ApiFailure catch (failure) {
      if (!failure.unavailable) rethrow;
      return await _asKept(id) ?? (throw failure);
    } on TimeoutException catch (_) {
      return await _asKept(id) ?? super.details(id);
    }
  }

  Future<AudiobookDetails?> _asKept(String id) async {
    final details = await kept.details(id);
    if (details != null) learnBegan(id, (await kept.of(id))?.reading.known);
    return details;
  }

  @override
  Future<EarlierPlace?> earlier(AudiobookDetails now) async {
    final id = now.audiobook.id;
    EarlierPlace? over(
      String version,
      RecordedPlace? place,
      int revision,
      WhichReading reading,
    ) =>
        place != null &&
            version == now.version &&
            reading.isOver(began(id), revision: revision)
        ? (place: place, revision: revision, reading: reading)
        : null;
    try {
      final mine = await kept.whole(id);
      if (mine != null && mine.waiting) {
        return over(mine.version, mine.place, mine.revision, mine.reading);
      }
      final left = await _left.of(id);
      return left == null
          ? null
          : over(left.version, left.place, left.revision, left.reading);
    } on Object catch (_) {
      return null;
    }
  }

  bool isEarlier(KeptRecording mine) =>
      mine.waiting &&
      mine.reading.isOver(began(mine.id), revision: mine.revision);

  @override
  Future<void> leaveEarlier(String id, AudiobookPlace? there) =>
      _quietly(() async {
        if (await _left.of(id) case final left?) await _left.remove(left);
        final mine = await kept.whole(id);
        if (mine != null && mine.waiting) {
          await kept.sent(id, there, began: began(id));
        }
      });

  Future<AudiobookDetails> _asked(String id, KeptRecording mine) async {
    if (mine.waiting) await send(id);
    return super.details(id);
  }

  @override
  Future<Uint8List?> cover(String id, int size) async =>
      await super.cover(id, size) ?? await kept.cover(id);

  @override
  MusicSound sound(String id, int part, String version) =>
      KeptSound(kept, id, part, version, super.sound(id, part, version));

  @override
  Future<PlaceKept> keep(
    String id, {
    required String version,
    required RecordedPlace place,
    required int revision,
    required String key,
    WhichReading reading = anyReading,
  }) async {
    Future<PlaceKept> ask(int revision, String key, WhichReading reading) =>
        super.keep(
          id,
          version: version,
          place: place,
          revision: revision,
          key: key,
          reading: reading,
        );
    final mine = await _whole(id);
    if (mine == null) {
      final reply = await ask(revision, key, reading);
      if (reply.saved) await leaveEarlier(id, reply.place);
      return reply;
    }
    final which = mine.waiting && mine.reading.begins ? reading.begun : reading;
    var here = mine.version == version;
    if (here) {
      try {
        await kept.stay(id, place, revision, which);
      } on Object catch (_) {
        here = false;
      }
    }
    try {
      var reply = await ask(revision, key, which);
      final there = reply.place;
      if (!reply.saved && there != null && _ours(mine, there)) {
        reply = await ask(
          there.revision,
          operationId(),
          which.saved(reply.began),
        );
      }
      if (reply.saved) {
        await _quietly(() => kept.sent(id, reply.place, began: reply.began));
      }
      return reply;
    } on ApiFailure catch (failure) {
      if (!here || !failure.unavailable) rethrow;
      await _quietly(() => kept.doubted(id, place));
      return (
        saved: true,
        place: AudiobookPlace(
          part: place.part,
          atMs: place.at,
          revision: revision,
          savedAt: DateTime.now().millisecondsSinceEpoch ~/ 1000,
        ),
        began: which.known,
      );
    }
  }

  bool _ours(KeptRecording mine, AudiobookPlace there) =>
      mine.doubt != null && AudiobookJournal.at(there) == mine.doubt;

  Future<bool> send(String id) async {
    final mine = await kept.whole(id);
    final here = mine?.place;
    if (mine == null || here == null || !mine.waiting) return true;
    final (:arrived, :there) = await _deliver(
      id,
      version: mine.version,
      here: here,
      revision: mine.revision,
      reading: mine.reading,
      ours: (there) => _ours(mine, there),
      parts: () async => (await kept.details(id))?.parts,
    );
    switch (arrived) {
      case true:
        await _settled(id, here, there);
      case false:
        await kept.sent(id, there, began: began(id));
      case null:
    }
    return arrived != null;
  }

  Future<({bool? arrived, AudiobookPlace? there})> _deliver(
    String id, {
    required String version,
    required RecordedPlace here,
    required int revision,
    required WhichReading reading,
    required bool Function(AudiobookPlace there) ours,
    required Future<List<AudiobookPart>?> Function() parts,
  }) async {
    final there = await place(id);
    final arrived = there != null && ours(there);
    if (!arrived && reading.isOver(began(id), revision: revision)) {
      return (arrived: null, there: there);
    }
    final which = arrived ? reading.saved(began(id)) : reading;
    if (there != null &&
        there.revision != revision &&
        !arrived &&
        !reading.begins &&
        Recording.beyond(AudiobookJournal.at(there), here)) {
      return (arrived: false, there: there);
    }
    Future<({bool? arrived, AudiobookPlace? there})> ask(
      String version,
      RecordedPlace at,
    ) async {
      final reply = await super.keep(
        id,
        version: version,
        place: at,
        revision: there?.revision ?? 0,
        key: operationId(),
        reading: which,
      );
      return (arrived: reply.saved ? true : null, there: reply.place);
    }

    try {
      return await ask(version, here);
    } on ApiFailure catch (failure) {
      if (failure.code != 'audiobook_changed') rethrow;
      final now = await super.details(id), old = await parts();
      final part = old == null ? null : sameFile(old, here.part, now.parts);
      if (part == null) return (arrived: false, there: there);
      return ask(now.version, (part: part, at: here.at));
    }
  }

  Future<void> setAside(String id) async {
    final mine = await kept.of(id), here = mine?.place;
    if (mine == null || here == null || !mine.waiting) return;
    final details = await kept.details(id);
    await _left.keep(
      LeftHearing.of(
        id,
        version: mine.version,
        place: here,
        revision: mine.revision,
        reading: mine.reading,
        parts: details?.parts ?? const [],
      ),
    );
    await _settled(id, here, null);
  }

  Future<int> _sendLeft() async {
    var sent = 0;
    for (final left in await _left.all()) {
      try {
        final (:arrived, there: _) = await _deliver(
          left.recording,
          version: left.version,
          here: left.place,
          revision: left.revision,
          reading: left.reading,
          ours: (_) => false,
          parts: () async => left.parts,
        );
        if (arrived == null) continue;
        await _left.remove(left);
        if (arrived) sent++;
      } on ApiFailure catch (failure) {
        if (failure.unavailable) return sent;
        if (neverStorable(failure)) await _left.remove(left);
      }
    }
    return sent;
  }

  Future<void> _settled(
    String id,
    RecordedPlace sent,
    AudiobookPlace? there,
  ) async {
    if ((await kept.of(id))?.place == sent) {
      await kept.sent(id, there, began: began(id));
    }
  }

  Future<int> sendAll() async {
    var sent = 0;
    _refused.clear();
    try {
      sent += await _sendLeft();
    } on Object catch (_) {}
    for (final one in await kept.list()) {
      if (!one.waiting) continue;
      try {
        if (await send(one.id)) sent++;
      } on ApiFailure catch (failure) {
        if (failure.unavailable) return sent;
        if (failure.status == 404) _refused.add(one.id);
      } on Object catch (_) {
        continue;
      }
    }
    return sent;
  }
}

class KeptSound implements MusicSound {
  KeptSound(this._kept, this._id, this._part, this._version, this._streamed);
  final KeptRecordings _kept;
  final String _id, _version;
  final int _part;
  final MusicSound _streamed;
  bool _here = false;

  @override
  Uri get address => _streamed.address;

  @override
  Future<({int length, String type})> open() async =>
      await _found() ?? await _streamed.open();

  Future<({int length, String type})?> _found() async {
    try {
      final kept = await _kept.whole(_id);
      if (kept == null || kept.version != _version) return null;
      final part = (await _kept.details(_id))?.parts.elementAtOrNull(_part);
      if (part == null ||
          await _kept.files.length(_id, '$_part') != part.bytes) {
        return null;
      }
      _here = true;
      return (length: part.bytes, type: part.mediaType);
    } on Object catch (_) {
      return null;
    }
  }

  @override
  Future<Uint8List> read(int from, int count) => _here
      ? _kept.files.read(_id, '$_part', from, count)
      : _streamed.read(from, count);

  @override
  void close() => _streamed.close();
}
