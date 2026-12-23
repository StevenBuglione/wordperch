import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:crypto/crypto.dart';
import 'package:flutter/foundation.dart';

import '../domain/app_lock.dart';
import 'biometrics.dart';
import 'lock_device.dart';
import 'native_session.dart';

enum LockAnswer { opened, wrong, waiting, unavailable }

enum LockTrouble { unreadable, damaged }

class LockFailure implements Exception {
  const LockFailure();
}

class AppLockKeeper extends ChangeNotifier {
  AppLockKeeper(this.vault, this.device, this.biometrics, {Random? random})
    : _random = random ?? Random.secure();
  static const storageKey = 'app.lock', secretName = 'app.lock';
  static const rounds = 600000;

  final CookieVault vault;
  final LockDevice device;
  final Biometrics biometrics;
  final Random _random;

  AppLock _state = const AppLock.off();
  LockRecord? _record;
  LockTrouble? _trouble;
  BiometricKind _kind = BiometricKind.none;
  bool _ready = false, _trusted = false, _checking = false, _disposed = false;
  bool _biometricsChanged = false;
  int _canvas = 0, _visit = 0;
  Future<Duration?>? _since;
  Completer<void>? _opened;

  bool get ready => _ready;
  bool get on => _record != null || _trouble != null;
  bool get covered => !_ready || _trouble != null || _state.locked;
  bool get always => _record?.always ?? false;
  bool get takesCode => _record?.code ?? false;
  bool get checking => _checking;
  bool get trusted => _record == null || _trusted;
  bool get usesBiometrics =>
      _record?.biometrics == true && _kind != BiometricKind.none;
  bool get biometricsChanged => _biometricsChanged;
  bool get offersBiometrics => usesBiometrics && _state.offersBiometrics;
  bool get prompting => _state.prompting;
  BiometricKind get kind => _kind;
  LockTrouble? get trouble => _trouble;
  AppLock get state => _state;

  Future<void> whenOpen() async {
    while (covered) {
      await (_opened ??= Completer<void>()).future;
    }
  }

  void _changed() {
    if (_disposed) return;
    notifyListeners();
    if (covered) return;
    _opened?.complete();
    _opened = null;
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }

  Future<Duration?> _uptime() async {
    try {
      return await device.uptime();
    } on Object catch (_) {
      return null;
    }
  }

  Future<void> _quietly(Future<void> Function() work) async {
    try {
      await work();
    } on Object catch (_) {}
  }

  Future<void> _guard() =>
      _quietly(() => device.guard(on: on, canvas: _canvas));

  Future<void> paint(int canvas) async {
    if (_canvas == canvas) return;
    _canvas = canvas;
    if (on) await _guard();
  }

  Future<void> load() async {
    _trouble = null;
    _record = null;
    try {
      final saved = await vault.read(storageKey);
      _record = saved == null || saved.isEmpty
          ? null
          : LockRecord.decode(saved);
    } on FormatException catch (_) {
      _trouble = LockTrouble.damaged;
    } on Object catch (_) {
      _trouble = LockTrouble.unreadable;
    }
    final record = _record;
    if (record == null) {
      _state = const AppLock.off();
    } else {
      _state = AppLock.opened(always: record.always);
      final now = await _uptime();
      if (now != null && now < record.attempts.last) {
        _record = record.change(attempts: record.attempts.restarted(now));
        await _quietly(() => _save(_record));
      }
    }
    if (on) {
      await _guard();
      await refreshBiometrics();
    }
    _ready = true;
    _changed();
  }

  Future<void> refreshBiometrics() async {
    final before = _kind;
    await _quietly(() async => _kind = await biometrics.available());
    await _dropChanged();
    if (_ready && before != _kind) _changed();
  }

  Future<void> _dropChanged() async {
    final record = _record;
    if (record == null || !record.biometrics || _kind == BiometricKind.none) {
      return;
    }
    if (biometrics case final KeptSecrets secrets) {
      if (await secrets.kept(secretName) || record != _record) return;
      _record = record.change(biometricCheck: () => null);
      _biometricsChanged = true;
      await _quietly(() => _save(_record));
    }
  }

  Future<void> _save(LockRecord? record) =>
      vault.write(storageKey, record?.encode());

  Future<Duration> remaining() async {
    final attempts = _record?.attempts ?? const LockAttempts();
    final now = await _uptime();
    return now == null ? attempts.wait : attempts.remaining(now);
  }

  Future<LockAnswer> _check(String password) async {
    final record = _record;
    if (record == null || _checking) return LockAnswer.unavailable;
    _checking = true;
    _changed();
    try {
      final now = await _uptime();
      if (now == null) return LockAnswer.unavailable;
      if (record.attempts.remaining(now) > Duration.zero) {
        return LockAnswer.waiting;
      }
      final tried = record.change(attempts: record.attempts.failed(now));
      await _save(tried);
      _record = tried;
      final key = await device.derive(password, record.salt, record.rounds);
      if (!sameBytes(key, record.check)) return LockAnswer.wrong;
      await _forgive();
      return LockAnswer.opened;
    } on Object catch (_) {
      return LockAnswer.unavailable;
    } finally {
      _checking = false;
      _changed();
    }
  }

  void _move(AppLock next) {
    final closing = next.locked && !_state.locked;
    _state = next;
    if (next.locked) _trusted = false;
    if (closing) unawaited(_quietly(device.closed));
  }

  Future<void> _forgive() async {
    final record = _record;
    if (record == null || record.attempts.failures == 0) return;
    _record = record.change(attempts: const LockAttempts());
    await _quietly(() => _save(_record));
  }

  Future<LockAnswer> unlock(String password) async {
    if (!_state.locked) return LockAnswer.unavailable;
    final answer = await _check(password);
    if (answer != LockAnswer.opened) return answer;
    if (_state.away) return LockAnswer.unavailable;
    _move(_state.accepted());
    _changed();
    return answer;
  }

  Future<bool> unlockWithBiometrics(String reason) async {
    if (!_state.locked || !usesBiometrics || !await _matches(reason)) {
      return false;
    }
    return !_state.locked;
  }

  Future<bool> _matches(String reason) async {
    if (_state.prompting) return false;
    _state = _state.asked();
    _changed();
    String? secret;
    await _quietly(
      () async => secret = await biometrics.release(secretName, reason),
    );
    final expected = _record?.biometricCheck;
    final passed =
        secret != null &&
        expected != null &&
        sameBytes(sha256.convert(utf8.encode(secret!)).bytes, expected);
    _move(_state.answered(passed: passed));
    if (passed) {
      await _forgive();
    } else {
      await _dropChanged();
    }
    _changed();
    return passed;
  }

  Future<LockAnswer> trustPassword(String password) async {
    if (_state.locked) return LockAnswer.unavailable;
    final answer = await _check(password);
    if (answer == LockAnswer.opened && !_state.locked) {
      _trusted = true;
      _changed();
    }
    return answer;
  }

  Future<bool> trustBiometrics(String reason) async {
    if (_state.locked || !usesBiometrics || !await _matches(reason)) {
      return false;
    }
    if (_state.locked) return false;
    _trusted = true;
    _changed();
    return true;
  }

  void endTrust() => _trusted = false;

  void _requireTrust() {
    if (!trusted || covered) throw const LockFailure();
  }

  Uint8List _bytes(int count) => Uint8List.fromList(
    List.generate(count, (_) => _random.nextInt(256), growable: false),
  );

  Future<LockRecord> _recordFor(String password, {LockRecord? from}) async {
    if (!allowedPassword(password)) throw const LockFailure();
    final salt = _bytes(16);
    return LockRecord(
      salt: salt,
      check: await device.derive(password, salt, rounds),
      rounds: rounds,
      code: isLockCode(password),
      always: from?.always ?? false,
      biometricCheck: from?.biometricCheck,
    );
  }

  Future<void> _store(LockRecord? record) async {
    final encoded = record?.encode();
    await vault.write(storageKey, encoded);
    if (await vault.read(storageKey) != encoded) throw const LockFailure();
    _record = record;
  }

  Future<void> turnOn(String password) async {
    if (on || !_ready) throw const LockFailure();
    await _store(await _recordFor(password));
    _state = const AppLock.chosen(always: false);
    _trusted = true;
    _biometricsChanged = false;
    await _guard();
    await refreshBiometrics();
    _changed();
  }

  Future<void> changePassword(String password) async {
    _requireTrust();
    final record = _record;
    if (record == null) throw const LockFailure();
    await _store(await _recordFor(password, from: record));
    _changed();
  }

  Future<void> setAlways(bool value) async {
    _requireTrust();
    await _store(_record!.change(always: value));
    _state = _state.choose(always: value);
    _changed();
  }

  Future<bool> setBiometrics(bool value, String reason) async {
    _requireTrust();
    if (!value) {
      await _store(_record!.change(biometricCheck: () => null));
      await biometrics.forget(secretName);
      _changed();
      return true;
    }
    if (_kind == BiometricKind.none || _state.prompting) return false;
    _state = _state.asked();
    _changed();
    var passed = false;
    await _quietly(() async => passed = await biometrics.confirm(reason));
    _move(_state.answered(passed: false));
    try {
      if (!passed || covered || _record == null) return false;
      final secret = base64Encode(_bytes(32));
      await biometrics.keep(secretName, secret);
      final check = Uint8List.fromList(
        sha256.convert(utf8.encode(secret)).bytes,
      );
      try {
        await _store(_record!.change(biometricCheck: () => check));
      } on Object {
        await biometrics.forget(secretName);
        rethrow;
      }
      _biometricsChanged = false;
      return true;
    } on BiometricFailure {
      return false;
    } finally {
      _changed();
    }
  }

  Future<void> turnOff() async {
    _requireTrust();
    await _store(null);
    await clear();
  }

  Future<void> clear() async {
    _record = null;
    _trouble = null;
    _state = const AppLock.off();
    _trusted = false;
    _biometricsChanged = false;
    await _quietly(() => biometrics.forget(secretName));
    await _guard();
    _changed();
  }

  void left() {
    if (!on) return;
    _visit++;
    final before = _state;
    _move(before.left());
    if (identical(before, _state)) return;
    _since = _uptime();
    _changed();
  }

  Future<void> returned() async {
    if (_trouble == LockTrouble.unreadable) return load();
    if (!_state.away) return;
    final visit = _visit;
    final since = await (_since ?? Future<Duration?>.value());
    final now = await _uptime();
    if (visit != _visit || !_state.away) return;
    _move(_state.returned(since == null || now == null ? null : now - since));
    if (_state.locked) await refreshBiometrics();
    _changed();
  }
}
