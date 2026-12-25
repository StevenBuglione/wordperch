import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/backup_storage.dart';
import 'package:wordperch_playground/domain/server_backups.dart';
import 'package:wordperch_playground/domain/server_care.dart';
import 'package:wordperch_playground/domain/server_updates.dart';
import 'package:wordperch_playground/domain/wire_values.dart';

const name = 'wordperch-20261221-030000-nightly';
Json restore(String state) => {
  'backup': name,
  'state': state,
  'at': 5,
  'advice': 'Choose another one.',
};

void main() {
  final start = DateTime(2026, 12, 22, 9);

  test('the last backup leaves out those made before a restore', () {
    final backups = ServerBackups.from({
      'backups': [
        {'name': 'a', 'origin': 'before-restore', 'at': 9, 'bytes': 1},
        {'name': 'b', 'origin': 'nightly', 'at': 8, 'bytes': 1},
        {'name': 'c', 'origin': 'manual', 'at': 7, 'bytes': 1},
      ],
      'running': {'state': 'running', 'done': 1, 'total': 4},
      'nightly': true,
    });
    expect(backups.last?.name, 'b');
    expect(backups.share, .25);
    expect(backups.restoring, isFalse);
    expect(backups.saved.map((b) => b.origin), BackupOrigin.values.reversed);
    final fresh = ServerBackups.from({'backups': <Json>[], 'nightly': false});
    expect((fresh.last, fresh.share, fresh.running), (null, null, null));
  });

  test('a failed restore is mentioned for a day', () {
    ServerBackups found(String state) => ServerBackups.from({
      'backups': <Json>[],
      'nightly': true,
      'restore': {'backup': name, 'state': state, 'at': 100000},
    });
    DateTime at(int seconds) =>
        DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
    expect(found('failed').unrestored(at(100060)), isNotNull);
    expect(found('failed').unrestored(at(186500)), isNull);
    expect(found('done').unrestored(at(100060)), isNull);
  });

  test('an alert put off is kept apart, and older servers have none', () {
    Json alert(String kind) => {
      'id': '$kind:',
      'kind': kind,
      'name': '',
      'since': 5,
    };
    final data = {
      'alerts': [alert('disk_full')],
      'setAside': [alert('backup_failed'), alert('not_known_here')],
    };
    expect(ServerAlert.all(data).single.id, 'disk_full:');
    expect(ServerAlert.setAside(data).map((alert) => alert.id), [
      'backup_failed:',
      'not_known_here:',
    ]);
    expect(ServerAlert.setAside({'alerts': <Json>[]}), isEmpty);
  });

  test('an update that failed at night is an alert that opens Updates', () {
    final failed = ServerAlert.all({
      'alerts': [
        {
          'id': 'update_failed:0.2.0/5',
          'kind': 'update_failed',
          'name': '0.2.0',
          'action': 'open_update',
          'since': 5,
        },
      ],
    }).single;
    expect((failed.name, failed.fix), ('0.2.0', ServerFix.update));
  });

  test('an alert this app never heard of is a trouble that opens Problems', () {
    final data = {
      'alerts': [
        {
          'id': 'roof_leaks:attic',
          'kind': 'roof_leaks',
          'name': 'Attic',
          'action': 'open_something_new',
          'since': 5,
          'more': {'anything': true},
        },
        {
          'id': 'cellar_floods:',
          'kind': 'cellar_floods',
          'action': 'open_backups',
          'since': 5,
        },
        {'id': 'no_kind'},
      ],
    };
    final found = ServerAlert.all(data);
    expect(
      [for (final one in found) (one.troubling, one.understood, one.fix)],
      [(true, false, ServerFix.problems), (true, false, ServerFix.backups)],
    );
    expect(ServerAlert.setAside({'setAside': data['alerts']}), hasLength(2));
  });

  test('the app has words for every alert the server can send', () {
    final source = File(
      '../../crates/jobs-api/src/alerts.rs',
    ).readAsStringSync();
    final sent = {
      for (final kind in RegExp(r'Self::\w+ => "(\w+)"').allMatches(source))
        kind[1],
    };
    expect(sent, contains('plugin_failed'));
    expect(ServerAlert.known.toSet(), containsAll(sent));
  });

  test('a broken plugin is a trouble that opens its own page', () {
    final broken = ServerAlert.all({
      'alerts': [
        {
          'id': 'plugin_failed:maps',
          'kind': 'plugin_failed',
          'name': 'Maps',
          'action': 'open_plugins',
          'since': 5,
        },
      ],
    }).single;
    expect(
      (broken.troubling, broken.fix, broken.subject),
      (true, ServerFix.plugin, 'maps'),
    );
  });

  test('sizes are short and round the way people read them', () {
    expect(
      [
        900,
        1500000,
        12400000,
        999700000,
        1240000000,
        5e15.toInt(),
      ].map(fileSize),
      ['1 KB', '1.5 MB', '12 MB', '1.0 GB', '1.2 GB', '5000 TB'],
    );
  });

  test('a restore is followed through the restart until it is done', () {
    final watch = RestoreWatch(name, start);
    watch.heard(restore('preparing'));
    expect(watch.stage, RestoreStage.preparing);
    expect(watch.missed(Exception('refused'), start), isTrue);
    expect(watch.stage, RestoreStage.restarting);
    expect(watch.missed(const ApiFailure(502, 'x'), start), isTrue);
    watch.heard(restore('restarting'));
    expect((watch.stage, watch.ended), (RestoreStage.restarting, false));
    watch.heard(restore('done'));
    expect((watch.stage, watch.ended), (RestoreStage.done, true));
    watch.missed(Exception('later'), start);
    expect(watch.stage, RestoreStage.done);
  });

  test('a failed restore keeps the advice', () {
    final watch = RestoreWatch(name, start)..heard(restore('failed'));
    expect(
      (watch.stage, watch.advice),
      (RestoreStage.failed, 'Choose another one.'),
    );
  });

  test('a finished restore says whose way of signing in changed', () {
    RestoreWatch done(Json more) =>
        RestoreWatch(name, start)..heard({...restore('done'), ...more});
    final told = done({
      'accessKept': true,
      'passwords': ['Ann'],
      'passkeys': ['Bea'],
    });
    expect(
      [told.accessUnknown, told.changes.passwords, told.changes.passkeys],
      [
        false,
        ['Ann'],
        ['Bea'],
      ],
    );
    final unread = done({
      'accessKept': false,
      'passwords': null,
      'passkeys': null,
    });
    expect(
      (unread.accessUnknown, unread.changes.passwords, unread.changes.passkeys),
      (true, null, null),
    );
    final silent = done({});
    expect((silent.accessUnknown, silent.changes), (false, SignInChanges.none));
  });

  test('many people are named only in part', () {
    final people = ['Ann', 'Bea', 'Cal', 'Dot', 'Eve', 'Fay', 'Gus'];
    expect(namedPeople(people), (names: 'Ann, Bea, Cal, Dot, Eve', more: 2));
    expect(namedPeople(people.sublist(0, 6)).more, 0);
    expect(namedPeople(['Ann']), (names: 'Ann', more: 0));
  });

  test('an answer about another restore is not this one', () {
    final watch = RestoreWatch('another', start)..heard(restore('done'));
    expect(watch.stage, RestoreStage.preparing);
  });

  test('a server that stays away for minutes is called slow', () {
    final watch = RestoreWatch(name, start);
    final lost = Exception('refused');
    watch.missed(lost, start.add(const Duration(minutes: 3)));
    watch.missed(lost, start.add(const Duration(minutes: 7)));
    expect(watch.stage, RestoreStage.restarting);
    watch.missed(lost, start.add(const Duration(minutes: 8)));
    expect(watch.stage, RestoreStage.slow);
    watch.heard(restore('done'));
    expect(watch.stage, RestoreStage.done);
  });

  test('a refusal is not mistaken for a restart', () {
    final watch = RestoreWatch(name, start);
    expect(watch.missed(const ApiFailure(401, 'signed_out'), start), isFalse);
    expect(watch.stage, RestoreStage.preparing);
  });

  test('an alert without a button this app knows has none', () {
    final alerts = ServerAlert.all({
      'alerts': [
        {'id': 'disk_full', 'kind': 'disk_full', 'since': 1, 'name': '93%'},
        {
          'id': 'backup_failed',
          'kind': 'backup_failed',
          'since': 1,
          'action': 'back_up',
        },
      ],
    });
    expect(alerts.map((a) => (a.name, a.fix)), [
      ('93%', null),
      ('', ServerFix.backUp),
    ]);
  });

  test('only a newer version is shown, with a safe link', () {
    final same = ServerUpdate.from({
      'current': '1.0.0',
      'latest': '1.0.0',
      'newer': false,
      'checks': true,
      'install': 'nix',
    });
    expect((same.latest, same.install), (null, ServerInstall.nix));
    final newer = ServerUpdate.from({
      'current': '1.0.0',
      'latest': '1.1.0',
      'newer': true,
      'checks': true,
      'notes': 'javascript:alert(1)',
      'install': 'boat',
    });
    expect((newer.latest, newer.notes), ('1.1.0', null));
    expect(newer.install, ServerInstall.other);
    expect(
      [for (final install in ServerInstall.values) install.command != null],
      [false, true, false, false],
    );
  });

  Json copy(String made, {Json? fetching, int at = 5}) => {
    'backups': <Json>[],
    'nightly': true,
    'fetching': fetching,
    'restore': {'backup': made, 'state': 'preparing', 'at': at},
  };

  void look(RestoreWatch watch, Json data) {
    final found = ServerBackups.from(data);
    watch
      ..fetching(found)
      ..heard(found.restore);
  }

  test('a copy is followed from the storage to the finished restore', () {
    final before = copy('older');
    final watch = RestoreWatch.ofCopy(before['restore'] as Json, start);
    look(watch, copy('older', fetching: {'done': 1, 'total': 4}));
    expect((watch.stage, watch.fetched?.share), (RestoreStage.fetching, .25));
    look(watch, copy(name, at: 9));
    expect((watch.stage, watch.backup), (RestoreStage.preparing, name));
    expect(watch.missed(const ApiFailure(502, 'x'), start), isTrue);
    look(watch, {
      ...copy(name, at: 9),
      'restore': {...restore('done'), 'at': 12},
    });
    expect((watch.stage, watch.ofCopy), (RestoreStage.done, true));
  });

  test('a copy that never arrived says why and leaves the server alone', () {
    RestoreWatch ended(Json? fetching) {
      final before = copy('older');
      final watch = RestoreWatch.ofCopy(before['restore'] as Json, start);
      look(watch, copy('older', fetching: fetching));
      return watch;
    }

    final damaged = ended({'done': 4, 'total': 4, 'reason': 'copy_damaged'});
    expect(
      (damaged.stage, damaged.unfetched?.reason),
      (RestoreStage.failed, 'copy_damaged'),
    );
    expect(ended(null).unfetched?.reason, 'restore_interrupted');
  });

  test('servers before the storage came have no copies to show', () {
    final old = ServerBackups.from({'backups': <Json>[], 'nightly': true});
    expect((old.copies, old.storage, old.busy), (false, null, false));
    final off = ServerBackups.from({...copy('a'), 'storage': null});
    expect((off.copies, off.storage), (true, null));
    final on = ServerBackups.from({
      ...copy('a'),
      'storage': {
        'address': 'https://s3.example.com',
        'bucket': 'home',
        'on': true,
        'unconfirmed': false,
        'sending': {'done': 0, 'total': 0},
        'goneAt': 1000,
      },
    });
    expect((on.busy, on.storage?.sending?.share), (true, null));
    DateTime at(int seconds) =>
        DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
    expect(on.storage?.lostOne(at(1000 + 6 * 86400)), isTrue);
    expect(on.storage?.lostOne(at(1000 + 8 * 86400)), isFalse);
  });

  test('a recovery key reads on from line to line', () {
    expect(recoveryKeyLines('3A-4C-6D-7E', beside: 2), ['3A-4C-', '6D-7E']);
    expect(recoveryKeyLines('3A-4C', beside: 1), ['3A-', '4C']);
  });
}
