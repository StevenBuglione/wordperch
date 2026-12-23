import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/account_rules.dart';
import 'package:wordperch_playground/domain/setup_plan.dart';

Map<String, dynamic> progress({
  String owner = 'done',
  String library = 'todo',
  String invite = 'todo',
  String? ai = 'todo',
}) => {
  'steps': [
    {'id': 'owner', 'state': owner},
    {'id': 'library', 'state': library},
    {'id': 'preview', 'state': 'todo'},
    {'id': 'invite', 'state': invite},
    {'id': 'read', 'state': 'todo'},
  ],
  'ai': ?ai,
};

void main() {
  test('a new server starts at becoming the owner', () {
    expect(SetupPlan.fresh.next, SetupPart.owner);
    expect(SetupPlan.fresh.started, isFalse);
    expect(SetupPlan.fresh.canOpen(SetupPart.owner), isTrue);
    expect(SetupPlan.fresh.canOpen(SetupPart.books), isFalse);
  });

  test('the owner step needs a reading account too', () {
    final claimed = SetupPlan.read(progress(), hasAccount: false);
    expect(claimed.next, SetupPart.owner);
    expect(claimed.canOpen(SetupPart.people), isFalse);
    final reading = SetupPlan.read(progress(), hasAccount: true);
    expect(reading.next, SetupPart.books);
    expect(reading.canOpen(SetupPart.owner), isFalse);
  });

  test('setup carries on after the last finished or skipped step', () {
    final plan = SetupPlan.read(
      progress(library: 'done', ai: 'skipped'),
      hasAccount: true,
    );
    expect(plan.next, SetupPart.people);
    expect(plan.of(SetupPart.ai), PartState.later);
    expect(plan.canOpen(SetupPart.ai), isTrue);
    expect(plan.canOpen(SetupPart.books), isFalse);
    expect(
      SetupPlan.read(
        progress(library: 'done', ai: 'done', invite: 'skipped'),
        hasAccount: true,
      ).next,
      isNull,
    );
  });

  test('a server that knows no AI step does not hold setup up', () {
    final plan = SetupPlan.read(
      progress(library: 'done', invite: 'done', ai: null),
      hasAccount: true,
    );
    expect(plan.next, isNull);
  });

  test('only a setup link gives up its code', () {
    final code = 'c' * 43;
    expect(
      setupLinkCode(' https://a.example/team/reader/#/setup?code=$code\n'),
      code,
    );
    for (final entry in [
      code,
      'https://a.example/reader/#/setup',
      'https://a.example/reader/#/setup?code=${code}x',
      'https://a.example/reader/#/join?code=$code',
      'https://a.example/reader/?code=$code#/setup',
    ]) {
      expect(setupLinkCode(entry), isNull, reason: entry);
    }
  });

  test('account rules match the server', () {
    expect(validUsername('Ada.L-1_x'), isTrue);
    for (final name in ['ab', 'a b c', 'ñandú', 'a' * 65]) {
      expect(validUsername(name), isFalse, reason: name);
    }
    expect(longEnoughPassword('a' * 15), isTrue);
    expect(longEnoughPassword('  ${'a' * 14}  '), isFalse);
  });

  test('a reader’s name becomes a username the server takes', () {
    const names = {
      'Ada': 'ada',
      'Ada Lovelace': 'ada.lovelace',
      'José Ñandú': 'jose.nandu',
      'O’Brien & Sons': 'obrien.sons',
      ' .ada_reads. ': 'ada_reads',
      'Al': 'al.reader',
      '读者': 'reader',
      '': 'reader',
    };
    for (final MapEntry(key: name, value: made) in names.entries) {
      expect(suggestedUsername(name), made);
    }
    for (final name in [...names.keys, 'Æ' * 80, '${'a' * 63}. b']) {
      expect(validUsername(suggestedUsername(name)), isTrue, reason: name);
    }
  });

  test('a missing server key is told apart from a lost one', () {
    ServerKey read(String? key) => ServerKey.read({'key': ?key});
    expect(read('ready'), ServerKey.ready);
    expect(read('unavailable'), ServerKey.unavailable);
    expect(read('lost'), ServerKey.lost);
    expect(read(null), ServerKey.ready, reason: 'an older server says nothing');
  });
}
