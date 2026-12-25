import 'package:wordperch_playground/data/api.dart';

import 'backup_pages.dart';
import 'plugin_pages.dart';
import 'server_inventory.dart';
import 'update_pages.dart';

const _hour = 3600;
final _now = DateTime.now().millisecondsSinceEpoch ~/ 1000;

Map<String, Object?> _saved(String origin, int hoursAgo, int size) => {
  'name': 'sample-$hoursAgo',
  'origin': origin,
  'at': _now - hoursAgo * _hour,
  'bytes': size,
};

final _nights = [
  for (var night = 0; night < 9; night++)
    _saved('nightly', 12 + night * 24, 1240000000 - night * 1000000),
];

ServerScenario _backups(String name, Map<String, Object?> data) =>
    ServerScenario(
      'Backups: $name',
      {
        'GET admin/backups': {
          'backups': <Object>[],
          'nightly': true,
          'storage': null,
          ...data,
        },
      },
      path: const ['admin', 'backups'],
    );

const _copies = {
  'Backup copies',
  'Sending a backup copy',
  'Backup copies that fail',
  'Backup copies with the plugin off',
  'Backup copies after a restore',
  'Backup copies not confirmed',
};

final backupScenarios = [
  _backups('nine nights', {'backups': _nights}),
  _backups('one by hand', {
    'backups': [_saved('manual', 3, 900000)],
  }),
  _backups('before a restore', {
    'backups': [_saved('before-restore', 2, 900000)],
  }),
  _backups('none yet', {}),
  _backups('none, and none at night', {'nightly': false}),
  _backups('the last one failed', {
    'backups': _nights,
    'failed': {'advice': 'Free some space on your server.'},
  }),
  _backups('waiting to start', {
    'backups': _nights,
    'running': {'state': 'waiting'},
  }),
  _backups('making one', {
    'backups': _nights,
    'running': {'state': 'running', 'done': 1, 'total': 4},
  }),
  _backups('a restore that failed', {
    'backups': _nights,
    'restore': {
      'state': 'failed',
      'backup': 'sample-12',
      'at': _now - _hour,
      'advice': 'Try the backup before it.',
    },
  }),
  for (final page in backupPages)
    if (_copies.contains(page.name))
      ServerScenario(
        'Backups: ${page.name}',
        page.replies,
        path: const ['admin', 'backups'],
      ),
];

ServerScenario _plugins(
  String name,
  Map<String, Object> replies, {
  bool store = false,
}) => ServerScenario(
  'Plugins: $name',
  replies,
  path: const ['admin', 'plugins'],
  store: store,
);

final pluginScenarios = [
  _plugins('as they come', const {}),
  _plugins('after a restore', {'GET admin/marketplace': pluginsRestored}),
  _plugins('one waits', {'GET admin/marketplace': pluginWaiting}),
  _plugins('one has a newer version', {'GET admin/marketplace': pluginUpdate}),
  _plugins('from a store', const {}, store: true),
];

ServerScenario _updates(String name, Json state) => ServerScenario(
  'Updates: $name',
  {'GET admin/server-update': state},
  path: const ['admin', 'updates'],
);

final updateScenarios = [
  _updates('up to date', updateState()),
  _updates('never looked', {...updateState(), 'checkedAt': null}),
  _updates('not checked', {...updateState(), 'checks': false}),
  _updates('a new version', updateState(newer: true)),
  _updates(
    'a new version, not by itself',
    updateState(newer: true, automatic: false),
  ),
  for (final state in [
    'asked',
    'preparing',
    'trying',
    'backingUp',
    'restarting',
    'checking',
  ])
    _updates(
      state,
      updateState(newer: true, more: updateChange(state, percent: 40)),
    ),
  _updates(
    'going back',
    updateState(updated: true, more: updateChange('trying', kind: 'back')),
  ),
  _updates(
    'just updated',
    updateState(
      updated: true,
      more: {...updateChange('done', percent: 100), ...updateBack()},
    ),
  ),
  _updates('went back by itself', updateFailed),
  _updates('nothing changed', updateRefused),
  _updates(
    'going back failed',
    updateState(
      updated: true,
      more: {
        ...updateChange('refused', kind: 'back', code: 'busy'),
        ...updateBack(),
      },
    ),
  ),
  _updates(
    'on another kind of server',
    updateState(newer: true, install: 'container', automatic: null),
  ),
];
