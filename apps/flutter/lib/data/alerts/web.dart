import 'dart:convert';
import 'dart:js_interop';

import '../api.dart';
import 'device.dart';

@JS('wordperchAlerts')
external _Alerts? get _web;

extension type _Alerts(JSObject _) implements JSObject {
  external bool get supported;
  external String get form;
  external String get name;
  external JSPromise<JSBoolean> allow();
  external void show(String tag, String title, String body);
  external JSPromise<JSString?> subscribe(String key);
  external JSPromise<JSAny?> unsubscribe();
}

Future<String?> givenName() async => null;

Future<AlertDevice?> device() async {
  final service = _web;
  return service != null && service.supported ? _Browser(service) : null;
}

class _Browser implements AlertDevice {
  _Browser(this.web) : form = web.form, name = web.name;
  final _Alerts web;
  @override
  final String form, name;
  @override
  String get service => "this browser's push service";
  @override
  bool get localReminders => false;
  @override
  bool get background => false;
  @override
  int get slackSeconds => 0;
  @override
  Future<bool> allow() async => (await web.allow().toDart).toDart;
  @override
  Future<void> show(String tag, String title, String body) async =>
      web.show(tag, title, body);
  @override
  Future<Json?> subscribe(Json config) async {
    final key = config['webPushKey'];
    if (key is! String || key.isEmpty) return null;
    final result = await web
        .subscribe(key)
        .toDart
        .timeout(const Duration(seconds: 15));
    return result == null ? null : jsonDecode(result.toDart) as Json;
  }

  @override
  Future<void> unsubscribe() async {
    await web.unsubscribe().toDart.timeout(const Duration(seconds: 3));
  }

  @override
  Future<void> reminders(List<int> times, String title, String body) async {}
  @override
  Future<void> watch(bool enabled) async {}
}
