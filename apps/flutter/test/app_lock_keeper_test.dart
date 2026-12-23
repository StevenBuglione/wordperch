import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/app_lock.dart';
import 'package:wordperch_playground/data/biometrics.dart';
import 'package:wordperch_playground/domain/app_lock.dart';

import 'support/lock.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late LockFixture f;
  setUp(() => f = LockFixture());
  LockRecord saved() =>
      LockRecord.decode(f.vault.values[AppLockKeeper.storageKey]!);

  test('A phone without a lock opens and guards nothing', () async {
    await f.keeper.load();
    expect(f.keeper.on, false);
    expect(f.keeper.covered, false);
    expect(f.phone.guarded, false);
    await f.away(const Duration(days: 1));
    expect(f.keeper.covered, false);
  });

  test('Nothing opens before the lock has been read', () {
    expect(f.keeper.ready, false);
    expect(f.keeper.covered, true);
  });

  test('The password is never kept, only a salted slow check', () async {
    await f.locked(password: 'river gate');
    final stored = f.vault.values.values.join();
    expect(stored, isNot(contains('river')));
    expect(saved().rounds, greaterThanOrEqualTo(600000));
    expect(saved().salt.toSet().length, greaterThan(1));
    final first = saved();
    await f.keeper.unlock('river gate');
    await f.keeper.trustPassword('river gate');
    await f.keeper.changePassword('river gate');
    expect(sameBytes(first.salt, saved().salt), false);
    expect(sameBytes(first.check, saved().check), false);
  });

  test('A short password is refused', () async {
    await f.keeper.load();
    await expectLater(f.keeper.turnOn('12345'), throwsA(isA<LockFailure>()));
    expect(f.keeper.on, false);
  });

  test('A lock that could not be saved is not turned on', () async {
    await f.keeper.load();
    f.vault.broken = true;
    await expectLater(f.keeper.turnOn('246810'), throwsStateError);
    expect(f.keeper.on, false);
    expect(f.keeper.covered, false);
  });

  test('Every restart is locked until the password is right', () async {
    await f.locked();
    expect(f.keeper.covered, true);
    expect(f.phone.guarded, true);
    expect(await f.keeper.unlock('135791'), LockAnswer.wrong);
    expect(f.keeper.covered, true);
    expect(await f.keeper.unlock('246810'), LockAnswer.opened);
    expect(f.keeper.covered, false);
    expect(saved().attempts.failures, 0);
    await f.restart();
    expect(f.keeper.covered, true);
  });

  test('Five minutes away locks by running time', () async {
    await f.locked();
    await f.keeper.unlock('246810');
    await f.away(const Duration(minutes: 4, seconds: 59));
    expect(f.keeper.covered, false);
    await f.away(const Duration(minutes: 5));
    expect(f.keeper.covered, true);
  });

  test('A clock that cannot be read locks', () async {
    await f.locked();
    await f.keeper.unlock('246810');
    f.phone.stopped = true;
    await f.away(Duration.zero);
    expect(f.keeper.covered, true);
  });

  test('Leaving again while returning keeps the first time', () async {
    await f.locked();
    await f.keeper.unlock('246810');
    f.keeper.left();
    await Future<void>.delayed(Duration.zero);
    f.phone.time += const Duration(minutes: 1);
    final back = f.keeper.returned();
    f.keeper.left();
    await back;
    expect(f.keeper.state.away, true);
    f.phone.time += const Duration(minutes: 5);
    await f.keeper.returned();
    expect(f.keeper.covered, true);
  });

  test('Always ask locks on the way out', () async {
    await f.locked(always: true);
    await f.keeper.unlock('246810');
    f.phone.calls.clear();
    f.keeper.left();
    expect(f.keeper.covered, true);
    expect(f.phone.calls, ['closed']);
  });

  test('A password finished after leaving does not open the app', () async {
    await f.locked(always: true);
    f.phone.slow = () async => f.keeper.left();
    expect(await f.keeper.unlock('246810'), LockAnswer.unavailable);
    expect(f.keeper.covered, true);
  });

  group('Wrong passwords', () {
    test('Wait, survive a restart and count before they are checked', () async {
      await f.locked();
      for (var i = 0; i < 5; i++) {
        f.phone.time += const Duration(minutes: 1);
        expect(await f.keeper.unlock('000000'), LockAnswer.wrong);
      }
      expect(await f.keeper.remaining(), const Duration(seconds: 30));
      expect(await f.keeper.unlock('246810'), LockAnswer.waiting);
      await f.restart();
      expect(await f.keeper.unlock('246810'), LockAnswer.waiting);
      f.phone.time += const Duration(seconds: 30);
      f.phone.slow = () async {
        expect(saved().attempts.failures, 6);
      };
      expect(await f.keeper.unlock('246810'), LockAnswer.opened);
      expect(saved().attempts.failures, 0);
    });

    test('Restarting the phone starts the wait again', () async {
      await f.locked();
      for (var i = 0; i < 5; i++) {
        f.phone.time += const Duration(minutes: 1);
        await f.keeper.unlock('000000');
      }
      f.phone.time = const Duration(seconds: 20);
      await f.restart();
      expect(await f.keeper.remaining(), const Duration(seconds: 30));
      f.phone.time += const Duration(seconds: 30);
      expect(await f.keeper.unlock('246810'), LockAnswer.opened);
    });

    test('An attempt that cannot be counted is not checked', () async {
      await f.locked();
      f.vault.broken = true;
      expect(await f.keeper.unlock('246810'), LockAnswer.unavailable);
      expect(f.keeper.covered, true);
    });

    test('Only one password is checked at a time', () async {
      await f.locked();
      final first = f.keeper.unlock('246810');
      expect(await f.keeper.unlock('246810'), LockAnswer.unavailable);
      expect(await first, LockAnswer.opened);
    });

    test('Settings and the lock screen share the same count', () async {
      await f.locked();
      await f.keeper.unlock('246810');
      for (var i = 0; i < 5; i++) {
        f.phone.time += const Duration(minutes: 1);
        expect(await f.keeper.trustPassword('000000'), LockAnswer.wrong);
      }
      await f.restart();
      expect(await f.keeper.unlock('246810'), LockAnswer.waiting);
    });
  });

  group('Changing the lock', () {
    setUp(() async {
      await f.locked();
      await f.keeper.unlock('246810');
    });

    test('Needs the password first', () async {
      for (final change in [
        f.keeper.turnOff,
        () => f.keeper.setAlways(true),
        () => f.keeper.changePassword('975310'),
        () => f.keeper.setBiometrics(true, 'Check'),
      ]) {
        await expectLater(change(), throwsA(isA<LockFailure>()));
      }
      expect(await f.keeper.trustPassword('246810'), LockAnswer.opened);
      await f.keeper.changePassword('975310');
      f.keeper.endTrust();
      await expectLater(f.keeper.turnOff(), throwsA(isA<LockFailure>()));
      expect(await f.keeper.trustPassword('246810'), LockAnswer.wrong);
      expect(await f.keeper.trustPassword('975310'), LockAnswer.opened);
      await f.keeper.turnOff();
      expect(f.vault.values, isEmpty);
      expect(f.phone.guarded, false);
      await f.restart();
      expect(f.keeper.covered, false);
    });

    test('Leaving ends the permission', () async {
      await f.keeper.trustPassword('246810');
      await f.away(const Duration(minutes: 5));
      await f.keeper.unlock('246810');
      expect(f.keeper.trusted, false);
    });
  });

  group('Face ID', () {
    test('Opens the app and is asked for once', () async {
      await f.locked(face: true);
      expect(f.keeper.offersBiometrics, true);
      expect(await f.keeper.unlockWithBiometrics('Open'), true);
      expect(f.keeper.covered, false);
      expect(f.biometrics.prompts, 1);
    });

    test('A refusal waits for a tap, and the password still works', () async {
      await f.locked(face: true, always: true);
      f.biometrics.matches = false;
      f.biometrics.during = () => f.away(const Duration(seconds: 2));
      expect(await f.keeper.unlockWithBiometrics('Open'), false);
      expect(f.keeper.offersBiometrics, false);
      expect(f.keeper.usesBiometrics, true);
      expect(await f.keeper.unlock('246810'), LockAnswer.opened);
    });

    test('Always ask does not lock again behind the prompt', () async {
      await f.locked(face: true, always: true);
      f.biometrics.during = () => f.away(const Duration(seconds: 2));
      expect(await f.keeper.unlockWithBiometrics('Open'), true);
      expect(f.keeper.covered, false);
      f.keeper.left();
      expect(f.keeper.covered, true);
    });

    test('A swapped secret does not open the app', () async {
      await f.locked(face: true);
      f.biometrics.secrets[AppLockKeeper.secretName] = 'other';
      expect(await f.keeper.unlockWithBiometrics('Open'), false);
      expect(f.keeper.covered, true);
    });

    test('A new face turns it off until someone turns it on', () async {
      await f.locked(face: true);
      f.biometrics.secrets.clear();
      await f.restart();
      expect(f.keeper.usesBiometrics, false);
      expect(f.keeper.biometricsChanged, true);
      expect(saved().biometrics, false);
      expect(await f.keeper.unlockWithBiometrics('Open'), false);
      expect(await f.keeper.unlock('246810'), LockAnswer.opened);
      await f.keeper.trustPassword('246810');
      expect(await f.keeper.setBiometrics(true, 'Check'), true);
      expect(f.keeper.biometricsChanged, false);
    });

    test('Hides while the phone has none, and stays chosen', () async {
      await f.locked(face: true);
      f.biometrics.kind = BiometricKind.none;
      await f.restart();
      expect(f.keeper.usesBiometrics, false);
      expect(saved().biometrics, true);
      f.biometrics.kind = BiometricKind.face;
      await f.away(const Duration(seconds: 1));
      expect(f.keeper.usesBiometrics, true);
    });

    test('Turning it on needs a match, turning it off forgets it', () async {
      await f.locked();
      await f.keeper.unlock('246810');
      await f.keeper.trustPassword('246810');
      f.biometrics.matches = false;
      expect(await f.keeper.setBiometrics(true, 'Check'), false);
      expect(f.biometrics.secrets, isEmpty);
      f.biometrics.matches = true;
      expect(await f.keeper.setBiometrics(true, 'Check'), true);
      expect(await f.keeper.setBiometrics(false, 'Check'), true);
      expect(f.biometrics.secrets, isEmpty);
      expect(saved().biometrics, false);
    });

    test('Can approve a change in Settings', () async {
      await f.locked(face: true);
      await f.keeper.unlock('246810');
      expect(await f.keeper.trustBiometrics('Check'), true);
      await f.keeper.turnOff();
      expect(f.biometrics.secrets, isEmpty);
    });
  });

  test('Storage that cannot be read stays locked and recovers', () async {
    await f.locked();
    f.vault.broken = true;
    await f.restart();
    expect(f.keeper.covered, true);
    expect(f.keeper.trouble, LockTrouble.unreadable);
    expect(await f.keeper.unlock('246810'), LockAnswer.unavailable);
    f.vault.broken = false;
    await f.keeper.returned();
    expect(f.keeper.trouble, null);
    expect(await f.keeper.unlock('246810'), LockAnswer.opened);
  });

  test('A damaged lock never opens', () async {
    f.vault.values[AppLockKeeper.storageKey] = '{}';
    await f.keeper.load();
    expect(f.keeper.trouble, LockTrouble.damaged);
    expect(f.keeper.covered, true);
    expect(await f.keeper.unlock('246810'), LockAnswer.unavailable);
    await f.away(const Duration(seconds: 1));
    expect(f.keeper.covered, true);
  });

  test('Links and notifications wait until the app is open', () async {
    await f.locked();
    var opened = 0;
    f.keeper.whenOpen().then((_) => opened++).ignore();
    f.keeper.whenOpen().then((_) => opened++).ignore();
    await f.keeper.unlock('000000');
    await Future<void>.delayed(Duration.zero);
    expect(opened, 0);
    await f.keeper.unlock('246810');
    await Future<void>.delayed(Duration.zero);
    expect(opened, 2);
    await f.keeper.whenOpen();
  });
}
