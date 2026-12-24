import 'wire_values.dart';

enum ServerFix { backUp, backups, libraries, plugins, update }

class ServerAlert {
  const ServerAlert(this.id, this.kind, this.since, this.name, this.fix);

  factory ServerAlert.from(Json row) => ServerAlert(
    row['id'] as String,
    row['kind'] as String,
    row['since'] as int? ?? 0,
    row['name'] as String? ?? '',
    switch (row['action']) {
      'back_up' => ServerFix.backUp,
      'open_backups' => ServerFix.backups,
      'open_libraries' => ServerFix.libraries,
      'open_plugins' => ServerFix.plugins,
      'open_update' => ServerFix.update,
      _ => null,
    },
  );

  static const known = {
    'backup_failed',
    'backup_missing',
    'copy_failed',
    'copy_gone',
    'disk_full',
    'library_silent',
    'approval_waiting',
    'server_update',
  };

  static const _calm = {'server_update', 'approval_waiting'};
  static const _backup = {'backup_failed', 'backup_missing'};

  bool get calm => _calm.contains(kind);
  bool get troubling => !calm;
  bool get aboutBackups => _backup.contains(kind);

  final String id, kind, name;
  final int since;
  final ServerFix? fix;

  static List<ServerAlert> all(Json data) => _read(data, 'alerts');
  static List<ServerAlert> setAside(Json data) => _read(data, 'setAside');

  static List<ServerAlert> _read(Json data, String list) => [
    for (final row in items(data, list))
      if (known.contains(row['kind'])) ServerAlert.from(row),
  ];
}

enum ServerInstall {
  container('docker compose pull\ndocker compose up -d'),
  nix(null),
  other(null);

  const ServerInstall(this.command);
  final String? command;
}

class ServerUpdate {
  ServerUpdate.from(Json data)
    : current = data['current'] as String? ?? '',
      latest = data['newer'] == true ? data['latest'] as String? : null,
      checks = data['checks'] == true,
      checkedAt = data['checkedAt'] as int?,
      notes = _link(data['notes'] as String?),
      install = switch (data['install']) {
        'container' => ServerInstall.container,
        'nix' => ServerInstall.nix,
        _ => ServerInstall.other,
      };

  final String current;
  final String? latest, notes;
  final bool checks;
  final int? checkedAt;
  final ServerInstall install;

  static String? _link(String? address) =>
      Uri.tryParse(address ?? '')?.scheme == 'https' ? address : null;
}
