import 'dart:convert';
import 'dart:math';
import '../api.dart';
import '../api/calls.g.dart';
import '../api/models.g.dart';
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
    await ApiCalls(api).pushRegister(
      reader: reader,
      device: id,
      body: PushDeviceInput(
        name_: device.name,
        form: PushDeviceInputForm.fromJson(device.form),
        utcOffsetMinutes: minutes,
        transport: PushDeviceInputTransport.fromJson(endpoint['transport']),
        endpoint: endpoint['endpoint'] as String,
        p256dh: endpoint['p256dh'] as String?,
        auth: endpoint['auth'] as String?,
      ),
    );
  }

  Future<void> remove(String id) =>
      ApiCalls(api).pushRemove(reader: reader, device: id);

  Future<bool> test(String id) async =>
      (await ApiCalls(api).pushTest(reader: reader, device: id)).sent;
}
