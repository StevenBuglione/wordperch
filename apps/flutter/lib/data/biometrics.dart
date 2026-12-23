import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

enum BiometricKind { none, face, fingerprint }

class BiometricFailure implements Exception {
  const BiometricFailure();
}

abstract interface class Biometrics {
  Future<BiometricKind> available();
  Future<bool> confirm(String reason);
  Future<void> keep(String name, String secret);
  Future<String?> release(String name, String reason);
  Future<void> forget(String name);
}

abstract interface class KeptSecrets {
  Future<bool> kept(String name);
}

Biometrics deviceBiometrics() {
  if (Zone.current[Biometrics] case final Biometrics sample) return sample;
  return !kIsWeb &&
          const {
            TargetPlatform.android,
            TargetPlatform.iOS,
          }.contains(defaultTargetPlatform)
      ? const PhoneBiometrics()
      : const NoBiometrics();
}

class NoBiometrics implements Biometrics, KeptSecrets {
  const NoBiometrics();
  @override
  Future<BiometricKind> available() async => BiometricKind.none;
  @override
  Future<bool> confirm(String reason) async => false;
  @override
  Future<void> keep(String name, String secret) async =>
      throw const BiometricFailure();
  @override
  Future<String?> release(String name, String reason) async => null;
  @override
  Future<void> forget(String name) async {}
  @override
  Future<bool> kept(String name) async => false;
}

class PhoneBiometrics implements Biometrics, KeptSecrets {
  const PhoneBiometrics();
  static const channel = MethodChannel('wordperch/biometrics');

  static String _checked(String name) =>
      RegExp(r'^[a-zA-Z0-9._-]{1,128}$').hasMatch(name)
      ? name
      : throw ArgumentError.value(name, 'name');

  Future<T> _ask<T>(String method, T otherwise, [Object? arguments]) async {
    try {
      return await channel.invokeMethod<T>(method, arguments) ?? otherwise;
    } on PlatformException catch (_) {
      return otherwise;
    } on MissingPluginException catch (_) {
      return otherwise;
    }
  }

  @override
  Future<BiometricKind> available() async =>
      BiometricKind.values.asNameMap()[await _ask('available', 'none')] ??
      BiometricKind.none;

  @override
  Future<bool> confirm(String reason) =>
      _ask('confirm', false, {'reason': reason});

  @override
  Future<void> keep(String name, String secret) async {
    final kept = await _ask('keep', false, {
      'name': _checked(name),
      'secret': secret,
    });
    if (!kept) throw const BiometricFailure();
  }

  @override
  Future<String?> release(String name, String reason) => _ask<String?>(
    'release',
    null,
    {'name': _checked(name), 'reason': reason},
  );

  @override
  Future<void> forget(String name) =>
      _ask<void>('forget', null, {'name': _checked(name)});

  @override
  Future<bool> kept(String name) =>
      _ask('kept', false, {'name': _checked(name)});
}
