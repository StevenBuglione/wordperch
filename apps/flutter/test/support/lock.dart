import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter/foundation.dart';
import 'package:wordperch_playground/data/app_lock.dart';
import 'package:wordperch_playground/data/biometrics.dart';
import 'package:wordperch_playground/data/lock_device.dart';
import 'package:wordperch_playground/data/native_session.dart';

class MemoryVault implements CookieVault {
  final values = <String, String>{};
  bool broken = false;
  @override
  Future<String?> read(String origin) async =>
      broken ? throw StateError('storage') : values[origin];
  @override
  Future<void> write(String origin, String? value) async {
    if (broken) throw StateError('storage');
    value == null ? values.remove(origin) : values[origin] = value;
  }
}

class TestPhone implements LockDevice {
  Duration time = const Duration(hours: 1);
  bool guarded = false, stopped = false;
  final calls = <String>[];
  Map<String, String> waiting = {};
  VoidCallback? front;
  Future<void> Function()? slow;

  @override
  Future<Duration> uptime() async => stopped ? throw StateError('clock') : time;
  @override
  Future<Uint8List> derive(String password, Uint8List salt, int rounds) async {
    await slow?.call();
    return Uint8List.fromList(
      sha256.convert([...utf8.encode('$password.$rounds'), ...salt]).bytes,
    );
  }

  @override
  Future<void> guard({required bool on, required int canvas}) async {
    guarded = on;
  }

  @override
  Future<void> reveal() async => calls.add('reveal');
  @override
  Future<void> closed() async => calls.add('closed');
  @override
  Future<void> leave() async => calls.add('leave');
  @override
  Future<Map<String, String>> unsent() async => waiting;
  @override
  Future<void> erase() async {
    calls.add('erase');
    waiting = {};
  }

  @override
  void listen(VoidCallback? front) => this.front = front;
}

class TestBiometrics implements Biometrics, KeptSecrets {
  BiometricKind kind = BiometricKind.face;
  bool matches = true;
  int prompts = 0;
  Future<void> Function()? during;
  final secrets = <String, String>{};

  Future<bool> _prompt() async {
    prompts++;
    await during?.call();
    return matches;
  }

  @override
  Future<BiometricKind> available() async => kind;
  @override
  Future<bool> confirm(String reason) => _prompt();
  @override
  Future<void> keep(String name, String secret) async => secrets[name] = secret;
  @override
  Future<String?> release(String name, String reason) async =>
      await _prompt() ? secrets[name] : null;
  @override
  Future<void> forget(String name) async => secrets.remove(name);
  @override
  Future<bool> kept(String name) async => secrets.containsKey(name);
}

class LockFixture {
  final vault = MemoryVault();
  final phone = TestPhone();
  final biometrics = TestBiometrics();
  late AppLockKeeper keeper = AppLockKeeper(vault, phone, biometrics);

  Future<AppLockKeeper> restart() async {
    keeper = AppLockKeeper(vault, phone, biometrics);
    await keeper.load();
    return keeper;
  }

  Future<AppLockKeeper> locked({
    String password = '246810',
    bool face = false,
    bool always = false,
  }) async {
    await keeper.load();
    await keeper.turnOn(password);
    if (face) await keeper.setBiometrics(true, 'Check');
    if (always) await keeper.setAlways(true);
    biometrics.prompts = 0;
    return restart();
  }

  Future<void> away(Duration time) async {
    keeper.left();
    await Future<void>.delayed(Duration.zero);
    phone.time += time;
    await keeper.returned();
  }
}
