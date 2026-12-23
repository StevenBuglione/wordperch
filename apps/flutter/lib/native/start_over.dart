import 'dart:async';

import 'package:http/http.dart' as http;

import '../data/alerts/host.dart' as host;
import '../data/api.dart';
import '../data/app_lock.dart';
import '../data/lock_device.dart';
import '../data/native_session.dart';
import '../data/system_shelf.dart';
import 'installation.dart';

class StartOver {
  const StartOver({
    required this.installations,
    required this.device,
    required this.removeSaved,
    required this.clearVault,
    this.connect = _client,
    this.quiet = _quietAlerts,
  });
  static const patience = Duration(seconds: 6);
  final Installations installations;
  final LockDevice device;
  final Future<void> Function() removeSaved, clearVault;
  final http.Client Function() connect;
  final Future<void> Function() quiet;

  static http.Client _client() => http.Client();

  static Future<void> _quietAlerts() async {
    final phone = await host.device();
    await phone?.unsubscribe();
    await phone?.watch(false);
    await phone?.reminders(const [], '', '');
  }

  Future<void> run() async {
    final server = await _lenient(installations.savedServer);
    if (server != null) await _lenient(() => _signOut(server));
    await _lenient(quiet);
    await const SystemShelf().clear();
    await removeSaved();
    await device.erase();
    await clearVault();
    if (await installations.vault.read(AppLockKeeper.storageKey) != null) {
      throw const LockFailure();
    }
    await installations.remember(server);
  }

  Future<T?> _lenient<T>(Future<T> Function() work) async {
    try {
      return await work().timeout(patience);
    } on Object catch (_) {
      return null;
    }
  }

  Future<void> _signOut(Uri server) async {
    final api = Api(
      server,
      client: connect(),
      cookies: NativeSession(server.origin, installations.vault),
      timeout: patience,
    );
    try {
      await api.signOut();
    } finally {
      api.close();
    }
  }
}
