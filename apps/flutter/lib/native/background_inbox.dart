import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;

import '../data/alerts/host.dart' as host;
import '../data/alerts/registration.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/native_session.dart';
import '../data/reader_account.dart';
import '../data/this_device.dart';
import '../domain/alert_policy.dart';
import 'installation.dart';

class _Snapshot implements CookieVault {
  const _Snapshot(this.vault);
  final CookieVault vault;
  @override
  Future<String?> read(String origin) => vault.read(origin);
  @override
  Future<void> write(String origin, String? value) async {}
}

const _inbox = MethodChannel('wordperch/inbox');

Future<void> pollInbox() async {
  bool ok = false;
  Api? connection;
  try {
    final values = await _inbox.invokeMapMethod<String, String>('current');
    if (values == null || values['alerts.device'] != 'on') return;
    final device = await host.device();
    if (device == null) return;
    final vault = _Snapshot(Vault());
    final uri = await Installations(
      vault,
      allowLoopback: kDebugMode,
    ).savedServer();
    if (uri == null) return;
    final cookies = NativeSession(uri.origin, vault);
    final api = connection = Api(
      uri,
      client: http.Client(),
      cookies: cookies,
      device: Future.value(deviceHeaders(device.form, device.name)),
      timeout: const Duration(seconds: 6),
    );
    if (await cookies.load(api.address(Operation.readerInbox)) == null) return;
    api.language = values['alerts.language'];
    final account = ReaderAccount(api);
    if (values['action'] == 'renew') {
      final id = values['push.device'];
      final subscription = await _inbox.invokeMapMethod<String, String>(
        'endpoint',
      );
      if (subscription == null ||
          id == null ||
          values['push.registered'] == null) {
        return;
      }
      final reader = await Accounts(api).me();
      if (await _inbox.invokeMethod<bool>('active') != true) return;
      await AlertRegistration(api, reader.id).register(
        id,
        device,
        subscription,
        DateTime.now().timeZoneOffset.inMinutes,
      );
      ok = true;
      return;
    }
    try {
      final preferences = await account.preferences();
      for (final name in AlertPolicy.preferences) {
        if (preferences[name] case final String value) {
          values['alerts.pref.$name'] = value;
        }
      }
    } on Object catch (_) {}
    final items = await account.inbox();
    if (await _inbox.invokeMethod<bool>('active') != true) return;
    final fresh = AlertPolicy(
      device.form,
      values,
    ).fresh(items, reading: false, hour: DateTime.now().hour);
    if (fresh != null) {
      for (final item in fresh.show) {
        await device.show(item.id, item.title, item.body);
      }
      await _inbox.invokeMethod<void>('seen', fresh.seen);
    }
    ok = true;
  } on Object catch (_) {
  } finally {
    connection?.close();
    await _inbox.invokeMethod<void>('done', ok);
  }
}
