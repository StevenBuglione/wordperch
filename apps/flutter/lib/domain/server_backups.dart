import 'backup_storage.dart';
import 'marketplace.dart';
import 'wire_values.dart';

enum BackupOrigin { manual, nightly, beforeRestore }

class SavedBackup {
  const SavedBackup(this.name, this.origin, this.at, this.bytes);

  factory SavedBackup.from(Json row) => SavedBackup(
    row['name'] as String,
    switch (row['origin']) {
      'nightly' => BackupOrigin.nightly,
      'before-restore' => BackupOrigin.beforeRestore,
      _ => BackupOrigin.manual,
    },
    row['at'] as int,
    row['bytes'] as int? ?? 0,
  );

  final String name;
  final BackupOrigin origin;
  final int at, bytes;
}

class ServerBackups {
  ServerBackups.from(Json data)
    : saved = [for (final row in items(data, 'backups')) SavedBackup.from(row)],
      running = data['running'] as Json?,
      failed = data['failed'] as Json?,
      nightly = data['nightly'] == true,
      restore = data['restore'] as Json?,
      copies = data.containsKey('storage'),
      storage = switch (data['storage']) {
        final Json storage => BackupStorage.from(storage),
        _ => null,
      },
      storagePlugin = switch (data['storagePlugin']) {
        final Json need => PluginNeed.fromJson(need),
        _ => null,
      },
      storageLost = data['storageLost'] == true,
      fetching = CopyShare.from(data['fetching'] as Json?),
      unfetched = CopyTrouble.from(data['fetching'] as Json?);

  final List<SavedBackup> saved;
  final Json? running, failed, restore;
  final bool nightly, copies, storageLost;
  final BackupStorage? storage;
  final PluginNeed? storagePlugin;
  final CopyShare? fetching;
  final CopyTrouble? unfetched;

  bool get busy => running != null || storage?.sending != null || bringing;

  bool get keyCopied =>
      storage?.on == true && storagePlugin == null && storage?.lastMade != null;

  bool get bringing => fetching != null && unfetched == null;

  SavedBackup? get last =>
      saved.where((b) => b.origin != BackupOrigin.beforeRestore).firstOrNull;

  double? get share {
    final done = running?['done'] as int? ?? 0;
    final total = running?['total'] as int? ?? 0;
    return total > 0 ? (done / total).clamp(0.0, 1.0) : null;
  }

  Json? unrestored(DateTime now) {
    final at = restore?['at'] as int? ?? 0;
    final age = now.millisecondsSinceEpoch ~/ 1000 - at;
    return restore?['state'] == 'failed' && age < 86400 ? restore : null;
  }

  bool get restoring =>
      restore?['state'] == 'preparing' || restore?['state'] == 'restarting';
}

String fileSize(int bytes) {
  const units = ['KB', 'MB', 'GB', 'TB'];
  var size = bytes / 1000;
  var unit = 0;
  while (size >= 999.5 && unit < units.length - 1) {
    size /= 1000;
    unit++;
  }
  final digits = size < 10 && unit > 0 ? 1 : 0;
  return '${size.toStringAsFixed(digits)} ${units[unit]}';
}

typedef NamedPeople = ({String names, int more});

NamedPeople namedPeople(List<String> people, {int most = 5}) {
  final shown = people.length > most + 1 ? most : people.length;
  return (names: people.take(shown).join(', '), more: people.length - shown);
}

class SignInChanges {
  const SignInChanges({this.passwords, this.passkeys});

  SignInChanges.from(Json? effects)
    : passwords = (effects?['passwords'] as List?)?.cast<String>(),
      passkeys = (effects?['passkeys'] as List?)?.cast<String>();

  static const none = SignInChanges(passwords: [], passkeys: []);

  final List<String>? passwords, passkeys;
}

enum RestoreStage { fetching, preparing, restarting, slow, done, failed }

class RestoreWatch {
  RestoreWatch(this.backup, this.begun) : _earlier = null;

  RestoreWatch.ofCopy(Json? earlier, this.begun)
    : _earlier = _mark(earlier),
      stage = RestoreStage.fetching;

  static (Object?, Object?) _mark(Json? restore) =>
      (restore?['backup'], restore?['at']);

  static const patience = Duration(minutes: 5);
  static const serverEnds = {502, 503, 504};

  final (Object?, Object?)? _earlier;
  String? backup;
  final DateTime begun;
  RestoreStage stage = RestoreStage.preparing;
  CopyShare? fetched;
  CopyTrouble? unfetched;
  DateTime? _lost;
  String? advice;
  bool accessUnknown = false;
  SignInChanges changes = SignInChanges.none;

  bool get ended => stage == RestoreStage.done || stage == RestoreStage.failed;

  bool get ofCopy => _earlier != null;

  void fetching(ServerBackups found) {
    if (ended || !ofCopy || backup != null) return;
    _lost = null;
    fetched = found.fetching;
    if (found.bringing) {
      stage = RestoreStage.fetching;
    } else if (found.unfetched == null && _mark(found.restore) != _earlier) {
      backup = found.restore?['backup'] as String?;
    } else {
      stage = RestoreStage.failed;
      unfetched =
          found.unfetched ?? const CopyTrouble('restore_interrupted', null);
      advice = unfetched?.advice;
    }
  }

  void heard(Json? restore) {
    if (ended) return;
    _lost = null;
    if (restore == null || restore['backup'] != backup) return;
    switch (restore['state']) {
      case 'preparing':
        stage = RestoreStage.preparing;
      case 'restarting':
        stage = RestoreStage.restarting;
      case 'done':
        stage = RestoreStage.done;
        final kept = restore['accessKept'] as bool?;
        accessUnknown = kept == false;
        if (kept != null) changes = SignInChanges.from(restore);
      case 'failed':
        stage = RestoreStage.failed;
        advice = restore['advice'] as String?;
    }
  }

  bool missed(Object failure, DateTime now) {
    if (ended) return true;
    final quiet =
        failure is! ApiFailure ||
        failure.status == 0 ||
        serverEnds.contains(failure.status);
    if (!quiet) return false;
    final lost = _lost ??= now;
    stage = now.difference(lost) >= patience
        ? RestoreStage.slow
        : RestoreStage.restarting;
    return true;
  }
}
