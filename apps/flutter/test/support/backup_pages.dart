import 'package:flutter/widgets.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/backup_storage.dart';
import 'package:wordperch_playground/domain/wire_values.dart' show items;
import 'package:wordperch_playground/reader/admin/common.dart' show dateAt;
import 'package:wordperch_playground/reader/admin/copy_storage.dart';
import 'package:wordperch_playground/reader/admin/decision_sheet.dart';
import 'package:wordperch_playground/reader/admin/recovery_key.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/studio/sample_copies.dart';

import 'phone_pages.dart';
import 'phone_tour.dart';

int _yesterdayAtFour() {
  final now = DateTime.now();
  final at = DateTime(now.year, now.month, now.day - 1, 4);
  return at.millisecondsSinceEpoch ~/ 1000;
}

final _made = _yesterdayAtFour();
const _key = '4HKQ-9TWC-7NYD-PX3G-RM6E-VJ4A-C9FT-7QKX';

Json _storage(Json more) => {
  'address': 'https://s3.example.com',
  'bucket': 'home-backups',
  'region': 'us-east-1',
  'keyId': 'SAMPLEKEY',
  'on': true,
  'unconfirmed': false,
  'last': {
    'number': 14,
    'madeAt': _made,
    'sentAt': _made + 300,
    'bytes': 1240000000,
  },
  ...more,
};

Map<String, Object> _backups(Json more) => {
  'admin/backups': {
    'backups': [
      {
        'name': 'sample-backup-1',
        'origin': 'nightly',
        'at': _made,
        'bytes': 1240000000,
      },
    ],
    'nightly': true,
    ...more,
  },
};

PhonePage _page(String name, Json more, [List<String> steps = const []]) =>
    PhonePage(
      name,
      (tour) async {
        await tour.visit(['admin', 'backups']);
        await tour.steps(steps);
      },
      replies: _backups(more),
      admin: true,
    );

PhonePage _sheet(String name, Future<void> Function(PhoneTour tour) open) =>
    PhonePage(
      name,
      (tour) async {
        await tour.visit(['admin', 'backups']);
        await open(tour);
      },
      replies: _backups({'storage': _storage({})}),
      admin: true,
    );

final backupPages = [
  _page('Backup copies', {'storage': _storage({})}),
  _page('Sending a backup copy', {
    'storage': _storage({
      'last': null,
      'sending': {'done': 3, 'total': 8},
    }),
  }),
  _page('Backup copies that fail', {
    'storage': _storage({
      'problem': {'reason': 'storage_key_refused', 'advice': '', 'since': 1},
    }),
  }),
  _page('Backup copies with the plugin off', {
    'storage': _storage({}),
    'storagePlugin': {'id': 's3-storage', 'name': 'S3 storage', 'state': 'OFF'},
  }),
  _page('Backup copies after a restore', {
    'storage': null,
    'storageLost': true,
  }),
  _page(
    'Backup copies set up again',
    {'storage': null, 'storageLost': true},
    ['Set up copying again'],
  ),
  _page('Backup copies not confirmed', {
    'storage': _storage({'on': false, 'unconfirmed': true, 'last': null}),
  }),
  _page('Fetching a backup copy', {
    'storage': null,
    'fetching': {'done': 3, 'total': 8},
  }),
  _page('Where copies go', {'storage': null}, ['Copy backups to storage']),
  _page(
    'Restore from storage',
    {'storage': _storage({})},
    ['Restore from storage'],
  ),
  _page('Backup storage', {'storage': _storage({})}, ['Storage']),
  _sheet(
    'Recovery key',
    (tour) => tour.sheet(RecoveryKeySheet(_key, (_) async {})),
  ),
  _sheet(
    'Confirm the recovery key',
    (tour) => tour.sheet(RecoveryKeySheet(null, (_) async {})),
  ),
  _sheet(
    'Choose a backup copy',
    (tour) => tour.panel(
      CopyList([
        for (final row in items(SampleCopies().copies(_made), 'copies'))
          StoredCopy.from(row),
      ]),
    ),
  ),
  _sheet(
    'Restore a backup copy',
    (tour) => tour.sheet(
      Builder(
        builder: (context) => DecisionSheet(context.words.copiesRestoreTitle, [
          context.words.copiesRestoreBody(dateAt(context, _made)),
        ], context.words.backupsRestoreConfirm),
      ),
    ),
  ),
];
