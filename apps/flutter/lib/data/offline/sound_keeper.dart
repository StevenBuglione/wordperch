import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../api.dart';
import '../api/models.g.dart';
import '../catalog.dart';
import '../network.dart';
import 'kept_recordings.dart';
import 'kept_shelf.dart';
import 'sound_carrier.dart';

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
    this.carrier,
  }) {
    _unheard = carrier?.listen(_wake);
  }
  final SoundCarrier? carrier;
  void Function()? _unheard;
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
  final _ready = <String, AudiobookDetails>{};
  final _ordered = <String, bool>{};
  final _again = <String, int>{}, _tries = <String, int>{};
  final _rests = <String, Timer>{};
  bool _running = false, _closed = false;
  Completer<void>? _nudge;

  KeptRecording? _fetching;
  KeptRecording? get fetching => _fetching;
  double? progress(String id) => _done[id];
  SoundWait? waitsFor(String id) => _waiting[id];
  SoundTrouble? troubleOf(String id) => _trouble[id];

  Future<void> keep(
    CatalogBook book,
    AudiobookDetails details, {
    required bool metered,
  }) async {
    final id = details.audiobook.id;
    _forget(id);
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
    await _passOn(id);
    _tell();
  }

  Future<void> _passOn(String id) async {
    if (_fetching?.id != id) return;
    final free = await network.unmetered();
    final next = _allowed(await _wanted(free), free);
    if (_fetching?.id == id) _fetching = next;
  }

  static KeptRecording? _allowed(List<KeptRecording> wanted, bool free) =>
      wanted.where((one) => free || one.metered).firstOrNull;

  Future<void> pause(String id) async {
    _stopped.add(id);
    _forget(id);
    final one = await kept.pause(id);
    if (one != null) await carrier?.stop(id);
    await _passOn(id);
    _wake();
    _tell();
  }

  Future<void> resume(String id, {required bool metered}) async {
    final one = await kept.resume(id, metered: metered);
    if (one == null) return;
    _stopped.remove(id);
    _done[id] = await kept.share(one);
    _tell();
    carryOn();
  }

  void carryOn() {
    _hurry();
    _wake();
    if (_running || _closed) return;
    _running = true;
    unawaited(
      (carrier == null ? _work() : _carry(carrier!))
          .catchError((Object _) {})
          .whenComplete(() => _running = false),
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
      if (!free) await kept.settle();
      final wanted = await _wanted(free);
      for (final one in wanted) {
        final held = !free && !one.metered;
        _done[one.id] ??= 0;
        if (held) _waiting[one.id] = SoundWait.wifi;
      }
      final next = _allowed(wanted, free);
      _fetching = next;
      _tell();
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
        if (failure.unavailable) await kept.settle();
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
    _ready.remove(id);
    _ordered.remove(id);
    _again.remove(id);
    _tries.remove(id);
    _rests.remove(id)?.cancel();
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
    final AudiobookDetails latest;
    try {
      latest = await shelf.fresh(id);
    } on ApiFailure catch (failure) {
      if (!failure.unavailable) rethrow;
      await _stillWanted(id);
      await kept.finish(now, began: shelf.began(id));
      return true;
    }
    if (latest.version != now.version) return false;
    await _picture(latest);
    await _stillWanted(id);
    await kept.finish(latest, began: shelf.began(id));
    return true;
  }

  Future<void> _stillWanted(String id) async {
    if (_closed || _stopped.contains(id) || await kept.of(id) == null) {
      throw const _Stopped();
    }
  }

  Future<void> _picture(AudiobookDetails now) async {
    final id = now.audiobook.id;
    if (!now.audiobook.cover) return;
    final cover = await shelf.cover(id, _cover);
    if (cover != null) await kept.files.put(id, 'cover', cover);
  }

  Future<void> _carry(SoundCarrier carrier) async {
    while (!_closed) {
      final nudge = _nudge = Completer<void>();
      final free = await network.unmetered();
      final wanted = await _wanted(free);
      if (wanted.isEmpty) {
        _tell();
        if (nudge.isCompleted) continue;
        return;
      }
      var more = false;
      for (final one in wanted) {
        final id = one.id, may = free || one.metered;
        _done[id] ??= 0;
        if (_rests.containsKey(id)) continue;
        if (!may) {
          _waiting[id] = SoundWait.wifi;
        } else if (_waiting[id] == SoundWait.wifi) {
          _waiting.remove(id);
        }
        try {
          if (await kept.complete(one)) {
            more = true;
            if (await _finish((await kept.written(one))!)) {
              _forget(id);
            } else {
              _ordered.remove(id);
              _ready[id] = await _prepared(one, picture: may);
            }
          } else if (_ordered[id] != one.metered) {
            final now = _ready[id] ??= await _prepared(one, picture: may);
            _ordered[id] = one.metered;
            await _order(carrier, one, now);
          }
        } on _Stopped catch (_) {
          if (_closed) return;
          _ordered.remove(id);
          if (await kept.of(id) == null) await kept.files.remove(id);
        } on ApiFailure catch (failure) {
          await _refused(one, failure);
        } on Object catch (_) {
          await _giveUp(one, SoundTrouble.room);
        }
      }
      final seen = await carrier.look(kept.owner);
      final dealt = <String>{};
      for (final answer in seen.answers) {
        final id = answer.recording, one = await kept.of(id);
        if (one == null || one.whole || dealt.contains(id)) continue;
        if (answer.stored && await kept.tagged(id, answer.part, answer.tag)) {
          _tries.remove(id);
          continue;
        }
        dealt.add(id);
        if (answer.stored || answer.code == 'changed') {
          await _restart(one);
        } else {
          await _refused(one, ApiFailure(answer.status, answer.code ?? ''));
        }
      }
      for (final one in wanted) {
        final id = one.id, bytes = seen.have[id];
        if (bytes == null || !_done.containsKey(id)) continue;
        _done[id] = (bytes / math.max(1, one.bytes)).clamp(0, 1);
        if (_waiting[id] == SoundWait.wifi) continue;
        if (seen.waits.contains(id)) {
          _waiting[id] = SoundWait.server;
        } else if (!_rests.containsKey(id)) {
          _waiting.remove(id);
        }
      }
      _tell();
      if (more || seen.answers.isNotEmpty) continue;
      await nudge.future;
    }
  }

  Future<void> _restart(KeptRecording one) async {
    final now = _ready.remove(one.id) ?? await kept.written(one);
    _ordered.remove(one.id);
    final times = _again[one.id] = (_again[one.id] ?? 0) + 1;
    if (times > _restarts || now == null) {
      return _giveUp(one, SoundTrouble.failed);
    }
    await kept.again(now);
  }

  Future<void> _refused(KeptRecording one, ApiFailure failure) async {
    final id = one.id;
    if (failure.code == 'room') return _giveUp(one, SoundTrouble.room);
    if (!failure.unavailable &&
        !failure.signedOut &&
        failure.status != 429 &&
        failure.code != 'audiobook_changed') {
      return _giveUp(one, SoundTrouble.failed);
    }
    _ready.remove(id);
    _ordered.remove(id);
    _waiting[id] = SoundWait.server;
    final tries = _tries[id] = (_tries[id] ?? 0) + 1;
    _rests[id]?.cancel();
    _rests[id] = Timer(
      Duration(seconds: waits[math.min(tries, waits.length) - 1]),
      () {
        _rests.remove(id);
        _wake();
      },
    );
  }

  void _hurry() {
    for (final rest in _rests.values) {
      rest.cancel();
    }
    _rests.clear();
    _ordered.clear();
  }

  Future<List<KeptRecording>> _wanted(bool free) async => [
    for (final one in await kept.all())
      if (!_stopped.contains(one.id) &&
          !one.paused &&
          (!one.whole || one.outdated && free && !_left.contains(one.id)))
        one,
  ];

  Future<AudiobookDetails> _prepared(
    KeptRecording one, {
    required bool picture,
  }) async {
    await shelf.send(one.id);
    final now = await shelf.fresh(one.id);
    final before = await kept.of(one.id);
    if (before == null || _closed) throw const _Stopped();
    if (now.version != before.version || before.outdated) {
      await kept.again(now);
    }
    if (picture) await _picture(now);
    return now;
  }

  Future<void> _order(
    SoundCarrier carrier,
    KeptRecording one,
    AudiobookDetails now,
  ) async {
    final id = one.id;
    final tags = (await kept.of(id))?.tags;
    if (tags == null || _stopped.contains(id)) throw const _Stopped();
    await carrier
        .order(kept.owner, await shelf.api.cookieFor(shelf.address(id, 0)), [
          for (final (i, part) in now.parts.indexed)
            if (await kept.files.length(id, '$i') != part.bytes)
              (
                recording: id,
                part: i,
                address: shelf.address(id, i),
                bytes: part.bytes,
                tag: tags['$i'] as String?,
                metered: one.metered,
              ),
        ]);
  }

  void _tell() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _unheard?.call();
    _hurry();
    _wake();
    super.dispose();
  }
}
