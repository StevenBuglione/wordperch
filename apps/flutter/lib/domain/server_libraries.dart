import 'marketplace.dart';
import 'server_care.dart';
import 'wire_values.dart';

enum LibrarySource { own, folder, added, server }

enum LibraryHealth { fine, paused, quiet, pluginAway, unwell }

class ServerLibrary {
  ServerLibrary(Json row, Set<String> quiet)
    : id = row['id'] as String,
      name = row['name'] as String,
      kind = row['kind'] as String? ?? '',
      location = row['location'] as String? ?? '',
      first = row['first'] == true,
      books = row['books'] as int?,
      accounts = row['accounts'] == true,
      linked = row['linkedReaders'] as int? ?? 0,
      need = switch (row['plugin']) {
        final Json need => PluginNeed.fromJson(need),
        _ => null,
      },
      health = switch (row['state']) {
        'disabled' => LibraryHealth.paused,
        _ when row['plugin'] is Json => LibraryHealth.pluginAway,
        _ when quiet.contains(row['id']) =>
          _onServer(row['kind']) ? LibraryHealth.unwell : LibraryHealth.quiet,
        'unavailable' => LibraryHealth.unwell,
        _ => LibraryHealth.fine,
      };

  static bool _onServer(Object? kind) =>
      const {'managed', 'folder', 'added'}.contains(kind);

  final String id, name, kind, location;
  final bool first, accounts;
  final int? books;
  final int linked;
  final PluginNeed? need;
  final LibraryHealth health;

  LibrarySource get source => switch (kind) {
    'managed' => LibrarySource.own,
    'folder' => LibrarySource.folder,
    'added' => LibrarySource.added,
    _ => LibrarySource.server,
  };

  String get plugin => kind.replaceFirst('wasm:', '').toLowerCase();
  bool get paused => health == LibraryHealth.paused;
  bool get troubled => switch (health) {
    LibraryHealth.fine || LibraryHealth.paused => false,
    LibraryHealth.quiet ||
    LibraryHealth.pluginAway ||
    LibraryHealth.unwell => true,
  };
  bool get canChange => !first && source != LibrarySource.added;
  bool get holdsFiles =>
      !paused &&
      (source == LibrarySource.own || source == LibrarySource.folder);

  static List<ServerLibrary> all(Json data, Set<String> quiet) => [
    for (final row in items(data, 'libraries')) ServerLibrary(row, quiet),
  ];
}

class LibraryTotals {
  LibraryTotals(List<ServerLibrary> all)
    : counted = [
        for (final one in all)
          if (!one.paused && one.books != null) one,
      ];
  final List<ServerLibrary> counted;

  int get books => counted.fold(0, (sum, one) => sum + one.books!);
  Iterable<ServerLibrary> get lastKnown =>
      counted.where((one) => one.troubled && one.books! > 0);
}

const _quiet = 'library_silent';

Set<String> quietLibraries(Json alerts) => {
  for (final alert in [
    ...ServerAlert.all(alerts),
    ...ServerAlert.setAside(alerts),
  ])
    if (alert.kind == _quiet && alert.id.startsWith('$_quiet:'))
      alert.id.substring(_quiet.length + 1),
};
