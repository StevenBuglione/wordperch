import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/app_lock.dart';

const _moment = Duration(milliseconds: 1), _soon = Duration(seconds: 3);

AppLock _unlocked({bool always = false}) =>
    AppLock.opened(always: always).asked().answered(passed: true);

void main() {
  group('When it locks', () {
    test('Off never locks', () {
      const off = AppLock.off();
      expect(off.left().returned(const Duration(days: 1)), off);
      expect(off.asked(), off);
      expect(off.offersBiometrics, false);
    });

    test('An app that starts with the lock on starts locked', () {
      for (final always in [true, false]) {
        final start = AppLock.opened(always: always);
        expect(start.locked, true);
        expect(start.offersBiometrics, true);
      }
    });

    test('Five minutes away locks and less does not', () {
      final open = _unlocked();
      expect(open.left().locked, false);
      expect(open.left().returned(_soon).phase, LockPhase.unlocked);
      expect(
        open.left().returned(AppLock.patience - _moment).phase,
        LockPhase.unlocked,
      );
      expect(open.left().returned(AppLock.patience).locked, true);
      expect(open.left().returned(const Duration(days: 9)).locked, true);
    });

    test('Time that cannot be trusted locks', () {
      final away = _unlocked().left();
      expect(away.returned(null).locked, true);
      expect(away.returned(-_soon).locked, true);
    });

    test('Always ask locks at once, before anyone returns', () {
      final away = _unlocked(always: true).left();
      expect(away.locked, true);
      expect(away.offersBiometrics, false);
      expect(away.returned(_moment).offersBiometrics, true);
    });

    test('Losing attention without leaving changes nothing', () {
      for (final always in [true, false]) {
        final open = _unlocked(always: always);
        expect(open.returned(const Duration(days: 1)), open);
      }
    });

    test('Leaving again counts from the first time', () {
      final away = _unlocked().left();
      expect(away.left(), away);
    });

    test('Turning it on leaves the app open', () {
      const chosen = AppLock.chosen(always: false);
      expect(chosen.phase, LockPhase.unlocked);
      expect(chosen.choose(always: true).left().locked, true);
    });
  });

  group('The Face ID prompt', () {
    test('Its own interruption never asks again', () {
      for (final always in [true, false]) {
        var lock = AppLock.opened(always: always).asked();
        expect(lock.offersBiometrics, false);
        lock = lock.left().returned(_soon);
        expect(lock.offersBiometrics, false);
        lock = lock.answered(passed: false);
        expect(lock.locked, true);
        expect(lock.offersBiometrics, false);
        lock = lock.returned(_soon);
        expect(lock.offersBiometrics, false);
      }
    });

    test('A match opens even when the prompt covered the app', () {
      for (final always in [true, false]) {
        final during = AppLock.opened(always: always).asked().left();
        expect(during.answered(passed: true).returned(_soon).locked, false);
        expect(during.returned(_soon).answered(passed: true).locked, false);
      }
    });

    test('A match does not outlast five minutes away', () {
      final lock = const AppLock.opened(
        always: true,
      ).asked().left().answered(passed: true);
      expect(lock.returned(AppLock.patience).locked, true);
    });

    test('A real absence asks once more', () {
      final refused = const AppLock.opened(
        always: false,
      ).asked().answered(passed: false);
      expect(refused.offersBiometrics, false);
      final back = refused.left().returned(_soon);
      expect(back.offersBiometrics, true);
      expect(back.asked().offersBiometrics, false);
    });

    test('Leaving while Settings asks still counts as leaving', () {
      final asking = _unlocked(always: true).asked().left();
      expect(asking.locked, false);
      expect(asking.answered(passed: false).locked, true);
      final patient = _unlocked().asked().left().answered(passed: false);
      expect(patient.locked, false);
      expect(patient.returned(AppLock.patience).locked, true);
    });

    test('An answer nobody asked for is ignored', () {
      const locked = AppLock.opened(always: false);
      expect(locked.answered(passed: true), locked);
    });
  });

  group('Wrong passwords', () {
    test('Wait longer each time', () {
      var attempts = const LockAttempts();
      final waits = <Duration>[];
      for (var i = 0; i < LockAttempts.waits.length + 2; i++) {
        attempts = attempts.failed(_soon);
        waits.add(attempts.wait);
      }
      expect(waits.take(LockAttempts.waits.length), LockAttempts.waits);
      expect(waits.last, LockAttempts.waits.last);
      for (var i = 2; i < LockAttempts.waits.length; i++) {
        expect(waits[i], greaterThan(waits[i - 1]));
      }
    });

    test('The wait runs down with the phone’s own running time', () {
      const failed = LockAttempts(5, Duration(minutes: 10));
      expect(
        failed.remaining(const Duration(minutes: 10)),
        const Duration(seconds: 30),
      );
      expect(
        failed.remaining(const Duration(minutes: 10, seconds: 20)),
        const Duration(seconds: 10),
      );
      expect(failed.remaining(const Duration(hours: 1)), Duration.zero);
    });

    test('Restarting the phone never shortens a wait', () {
      const failed = LockAttempts(5, Duration(hours: 9));
      expect(failed.remaining(_soon), failed.wait);
      final restarted = failed.restarted(_soon);
      expect(restarted.failures, 5);
      expect(restarted.remaining(_soon), failed.wait);
      expect(restarted.remaining(_soon + failed.wait), Duration.zero);
      expect(failed.restarted(const Duration(hours: 10)), same(failed));
    });
  });

  test('A password has at least six characters', () {
    for (final word in ['', '12345', 'five5', '😀😀😀😀😀']) {
      expect(allowedPassword(word), false, reason: word);
    }
    for (final word in ['123456', 'river gate', '😀😀😀😀😀😀']) {
      expect(allowedPassword(word), true, reason: word);
    }
    expect(allowedPassword('a' * 129), false);
    expect(isLockCode('123456'), true);
    expect(isLockCode('1234567'), false);
    expect(isLockCode('12345a'), false);
    expect(isLockCode('١٢٣٤٥٦'), false);
  });

  test('Comparing looks at every byte', () {
    expect(sameBytes([1, 2, 3], [1, 2, 3]), true);
    expect(sameBytes([1, 2, 3], [9, 2, 3]), false);
    expect(sameBytes([1, 2, 3], [1, 2, 9]), false);
    expect(sameBytes([1, 2, 3], [1, 2]), false);
  });

  group('What the phone keeps', () {
    final record = LockRecord(
      salt: Uint8List(16),
      check: Uint8List(32),
      rounds: 600000,
      code: true,
      always: true,
      biometricCheck: Uint8List(32),
      attempts: const LockAttempts(3, Duration(seconds: 40)),
    );

    test('Survives being saved', () {
      final read = LockRecord.decode(record.encode());
      expect(read.encode(), record.encode());
      expect(read.attempts.failures, 3);
      expect(read.always, true);
      expect(read.biometrics, true);
      expect(
        LockRecord.decode(
          record.change(biometricCheck: () => null).encode(),
        ).biometrics,
        false,
      );
    });

    test('Anything damaged is refused', () {
      final good = jsonDecode(record.encode()) as Map<String, Object?>;
      void refused(String source) => expect(
        () => LockRecord.decode(source),
        throwsFormatException,
        reason: source,
      );
      for (final source in ['', '{}', '[]', 'null', '{"version":1}']) {
        refused(source);
      }
      for (final change in <String, Object?>{
        'version': 2,
        'salt': 'AAAA',
        'check': 'AAAA',
        'rounds': 0,
        'failures': -1,
        'last': -1,
        'always': 'yes',
        'biometrics': 'AAAA',
      }.entries) {
        refused(jsonEncode({...good, change.key: change.value}));
      }
      refused(jsonEncode({...good, 'rounds': LockRecord.costliest + 1}));
      refused(jsonEncode({...good, 'biometrics': 5}));
    });
  });

  test('Work that has not reached the server is counted for everyone', () {
    final work = UnsentWork.count({
      'notes.waiting': '[{"id":"a"}]',
      'notes.waiting.https://one.example.reader.1': '[{"id":"b"},{"id":"c"}]',
      'notes.drafts.https://one.example.reader.1': '[{"id":"d"}]',
      'notes.words.https://one.example.reader.1': '[{"id":"e"}]',
      'cards.waiting.https://two.example.reader.2': '[{"reviewId":"r"}]',
      'saved.books': '[{"bookId":"x","placeUnsent":true},{"bookId":"y"}]',
      'notebook.unsent.https://one.example.reader.1': '["p","q"]',
      'chat.drafts.https://one.example.reader.1':
          '{"a":{"text":"Why?"},"b":{"text":"","spot":40},"c":{"text":"","queue":[{"text":"And then?"}]}}',
      'notes.lastReader': 'someone',
    });
    expect((work.notes, work.cards, work.places), (5, 1, 1));
    expect((work.pages, work.chats), (2, 2));
    expect(work.isEmpty, false);
    expect(UnsentWork.count(const {}).isEmpty, true);
    expect(UnsentWork.count({'saved.books': '[]'}).isEmpty, true);
    expect(UnsentWork.count({'notes.waiting.a': 'damaged'}).notes, 1);
    expect(UnsentWork.count({'notes.drafts.a': 'damaged'}).notes, 1);
    expect(UnsentWork.count({'saved.books': 'damaged'}).places, 1);
    expect(UnsentWork.count({'notebook.unsent.a': 'damaged'}).pages, 1);
    expect(
      UnsentWork.count({
        'chat.drafts.https://one.example.reader.1': 'damaged',
      }).chats,
      1,
    );
  });
}
