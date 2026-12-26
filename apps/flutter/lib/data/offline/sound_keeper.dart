import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../api.dart';
import '../api/models.g.dart';
import '../catalog.dart';
import '../network.dart';
import 'kept_recordings.dart';
import 'kept_shelf.dart';

enum SoundWait { wifi, server }

enum SoundTrouble { room, failed }

class _Stopped implements Exception {
  const _Stopped();
}

class SoundKeeper extends ChangeNotifier {
  SoundKeeper(
    this.kept,
    this.shelf,
    this.network, {
    this.piece = 1024 * 1024,
    this.waits = const [5, 10, 20, 40, 60],
  });
  final KeptRecordings kept;
  final KeptShelf shelf;
  final Network network;
  final int piece;
  final List<int> waits;
  static const large = 200 * 1000 * 1000;
  static const _cover = 1024, _restarts = 3;

  final _done = <String, double>{};
  final _waiting = <String, SoundWait>{};
  final _trouble = <String, SoundTrouble>{};
  final _stopped = <String>{}, _left = <String>{};
  bool _running = false, _closed = false;
  Completer<void>? _nudge;

  double? progress(String id) => _done[id];
  SoundWait? waitsFor(String id) => _waiting[id];
  SoundTrouble? troubleOf(String id) => _trouble[id];

  Future<void> keep(
    CatalogBook book,
    AudiobookDetails details, {
    required bool metered,
  }) async {
    final id = details.audiobook.id;
    _stopped.remove(id);
    _trouble.remove(id);
    _done[id] = 0;
    _tell();
    try {
      await kept.begin(book, details, metered: metered);
    } on Object catch (_) {
      _done.remove(id);
      _trouble[id] = SoundTrouble.room;
      _tell();
      return;
    }
    carryOn();
  }

  Future<void> allowMetered(String id) async {
    await kept.allowMetered(id);
    carryOn();
  }

  Future<void> stop(String id) async {
    _stopped.add(id);
    _forget(id);
    _wake();
    await kept.remove(id);
    _tell();
  }

  void carryOn() {
    _wake();
    if (_running || _closed) return;
    _running = true;
    unawaited(
      _work().catchError((Object _) {}).whenComplete(() => _running = false),
    );
  }

  void _wake() {
    if (_nudge case final nudge? when !nudge.isCompleted) nudge.complete();
  }

  Future<void> _work() async {
    var tries = 0;
    while (!_closed) {
      _nudge = Completer<void>();
      final free = await network.unmetered();
      final wanted = [
        for (final one in await kept.all())
          if (!one.whole || one.outdated && free && !_left.contains(one.id))
            one,
      ];
      for (final one in wanted) {
        final held = !free && !one.metered;
        _done[one.id] ??= 0;
        if (held) _waiting[one.id] = SoundWait.wifi;
      }
      _tell();
      final next = wanted.where((one) => free || one.metered).firstOrNull;
      if (next == null) {
        if (_nudge!.isCompleted) continue;
        return;
      }
      try {
        await _whole(next);
        tries = 0;
        _forget(next.id);
      } on _Stopped catch (_) {
        if (_closed) return;
        tries = 0;
        if (await kept.of(next.id) == null) await kept.files.remove(next.id);
      } on ApiFailure catch (failure) {
        if (!failure.unavailable &&
            failure.status != 429 &&
            failure.code != 'audiobook_changed') {
          await _giveUp(next, SoundTrouble.failed);
          continue;
        }
        _waiting[next.id] = SoundWait.server;
        _tell();
        final seconds = waits[math.min(tries++, waits.length - 1)];
        await Future.any([
          Future<void>.delayed(Duration(seconds: seconds)),
          _nudge!.future,
        ]);
      } on Object catch (_) {
        await _giveUp(next, SoundTrouble.room);
      }
      _tell();
    }
  }

  Future<void> _giveUp(KeptRecording one, SoundTrouble why) async {
    _forget(one.id);
    if (await kept.whole(one.id) != null) {
      _left.add(one.id);
    } else {
      _trouble[one.id] = why;
      await kept.remove(one.id);
    }
    _tell();
  }

  void _forget(String id) {
    _done.remove(id);
    _waiting.remove(id);
  }

  Future<void> _may(KeptRecording one) async {
    if (_closed || _stopped.contains(one.id)) throw const _Stopped();
    if (await network.unmetered()) return;
    if ((await kept.of(one.id))?.metered != true) throw const _Stopped();
  }

  Future<void> _whole(KeptRecording one) async {
    for (var i = 0; i < _restarts; i++) {
      await _may(one);
      await shelf.send(one.id);
      final now = await shelf.fresh(one.id);
      final before = await kept.of(one.id);
      if (before == null) throw const _Stopped();
      if (now.version != before.version || before.outdated) {
        await kept.again(now);
      }
      if (await _parts(one, now) && await _finish(now)) return;
    }
    throw const ApiFailure(409, 'music_changed');
  }

  Future<bool> _parts(KeptRecording one, AudiobookDetails now) async {
    final id = one.id, whole = math.max(1, KeptRecording.sizeOf(now));
    var before = 0;
    for (final (i, part) in now.parts.indexed) {
      var at = await kept.files.length(id, '$i');
      if (at > part.bytes) at = 0;
      while (at < part.bytes) {
        await _may(one);
        final reply = await shelf.part(
          id,
          i,
          at,
          math.min(at + piece, part.bytes) - 1,
        );
        await _may(one);
        if (reply.length != part.bytes ||
            !await kept.tagged(id, i, reply.tag)) {
          await kept.again(now);
          return false;
        }
        await kept.files.add(id, '$i', at, reply.bytes);
        at += reply.bytes.length;
        _waiting.remove(id);
        _done[id] = (before + at) / whole;
        _tell();
      }
      before += part.bytes;
    }
    return true;
  }

  Future<bool> _finish(AudiobookDetails now) async {
    final id = now.audiobook.id;
    final latest = await shelf.fresh(id);
    if (latest.version != now.version) return false;
    if (latest.audiobook.cover) {
      final cover = await shelf.cover(id, _cover);
      if (cover != null) await kept.files.put(id, 'cover', cover);
    }
    if (_stopped.contains(id)) throw const _Stopped();
    await kept.finish(latest);
    return true;
  }

  void _tell() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _wake();
    super.dispose();
  }
}
