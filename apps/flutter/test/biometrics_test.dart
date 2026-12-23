import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/biometrics.dart';

void main() {
  final messenger =
      TestWidgetsFlutterBinding.ensureInitialized().defaultBinaryMessenger;
  final asked = <MethodCall>[];
  void phone(Object? Function(MethodCall) answer) =>
      messenger.setMockMethodCallHandler(PhoneBiometrics.channel, (call) async {
        asked.add(call);
        return answer(call);
      });
  setUp(asked.clear);
  tearDown(() {
    debugDefaultTargetPlatformOverride = null;
    messenger.setMockMethodCallHandler(PhoneBiometrics.channel, null);
  });

  test('Only a phone system offers a face or fingerprint', () async {
    for (final platform in TargetPlatform.values) {
      debugDefaultTargetPlatformOverride = platform;
      final phone = const {
        TargetPlatform.android,
        TargetPlatform.iOS,
      }.contains(platform);
      expect(
        deviceBiometrics(),
        phone ? isA<PhoneBiometrics>() : isA<NoBiometrics>(),
      );
    }
    const none = NoBiometrics();
    expect(await none.available(), BiometricKind.none);
    expect(await none.confirm('Check'), false);
    expect(await none.release('app.lock', 'Open'), null);
    expect(await none.kept('app.lock'), false);
    await expectLater(
      none.keep('app.lock', 'secret'),
      throwsA(isA<BiometricFailure>()),
    );
  });

  test('The phone names what it has', () async {
    for (final kind in BiometricKind.values) {
      phone((_) => kind.name);
      expect(await const PhoneBiometrics().available(), kind);
    }
    phone((_) => 'palm');
    expect(await const PhoneBiometrics().available(), BiometricKind.none);
  });

  test('A secret is kept, released and forgotten by name', () async {
    phone(
      (call) => switch (call.method) {
        'keep' || 'kept' => true,
        'release' => 'secret',
        _ => null,
      },
    );
    const biometrics = PhoneBiometrics();
    await biometrics.keep('app.lock', 'secret');
    expect(await biometrics.kept('app.lock'), true);
    expect(await biometrics.release('app.lock', 'Open WordPerch'), 'secret');
    await biometrics.forget('app.lock');
    expect(asked.map((c) => c.method), ['keep', 'kept', 'release', 'forget']);
    expect(asked[2].arguments, {
      'name': 'app.lock',
      'reason': 'Open WordPerch',
    });
  });

  test('A refusal, an error and a missing host never pass', () async {
    const biometrics = PhoneBiometrics();
    Future<void> refused() async {
      expect(await biometrics.available(), BiometricKind.none);
      expect(await biometrics.confirm('Check'), false);
      expect(await biometrics.release('app.lock', 'Open'), null);
      expect(await biometrics.kept('app.lock'), false);
      await biometrics.forget('app.lock');
      await expectLater(
        biometrics.keep('app.lock', 'secret'),
        throwsA(isA<BiometricFailure>()),
      );
    }

    await refused();
    phone((_) => throw PlatformException(code: 'unavailable'));
    await refused();
    phone((_) => null);
    await refused();
  });

  test('A secret needs a plain name', () {
    phone((_) => true);
    for (final name in ['', 'a/b', 'a b', 'é', 'x' * 129]) {
      expect(
        () => const PhoneBiometrics().keep(name, 'secret'),
        throwsArgumentError,
      );
    }
    expect(asked, isEmpty);
  });
}
