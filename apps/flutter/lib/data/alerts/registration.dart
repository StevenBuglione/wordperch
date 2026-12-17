import 'dart:convert';
import 'dart:math';
import '../api.dart';
import 'device.dart';

String newPushId() {
  final random = Random.secure();
  return base64UrlEncode(
    List.generate(16, (_) => random.nextInt(256)),
  ).replaceAll('=', '');
}

/// All server operations use the current WordPerch reader. Never register
/// a TV, expose push key material to the UI, or issue a test on startup.
class AlertRegistration {
  const AlertRegistration(this.api, this.reader);
  final Api api;
  final String reader;
  Future<Json> config() => api.get(Operation.pushConfig, reader: reader);

  Future<void> register(
    String id,
    AlertDevice device,
    Json endpoint,
    int minutes,
  ) async {
    await api.call(
      Operation.pushRegister,
      reader: reader,
      path: {'device': id},
      body: {
        'name': device.name,
        'form': device.form,
        'utcOffsetMinutes': minutes,
        'transport': endpoint['transport'],
        'endpoint': endpoint['endpoint'],
        'p256dh': ?endpoint['p256dh'],
        'auth': ?endpoint['auth'],
      },
    );
  }

  Future<void> remove(String id) async {
    await api.call(Operation.pushRemove, reader: reader, path: {'device': id});
  }

  Future<bool> test(String id) async =>
      (await api.get(
        Operation.pushTest,
        reader: reader,
        path: {'device': id},
      ))['sent'] ==
      true;
}
