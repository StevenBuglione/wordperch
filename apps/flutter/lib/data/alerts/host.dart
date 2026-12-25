import 'dart:io';

import 'package:flutter/services.dart';

import '../api.dart';
import 'device.dart';

const _bridge = MethodChannel('wordperch/alerts');
Future<Map<String, String>?> _described() async =>
    Platform.isIOS || Platform.isAndroid
    ? await _bridge.invokeMapMethod<String, String>('device')
    : null;

Future<String?> givenName() async => (await _described())?['name'];

Future<AlertDevice?> device() async {
  final info = await _described();
  if (info == null || !const {'phone', 'tablet'}.contains(info['form'])) {
    return null;
  }
  return _Host(info['name']!, info['form']!);
}

class _Host implements AlertDevice {
  _Host(this.name, this.form);
  @override
  final String form, name;
  @override
  String get service => Platform.isAndroid
      ? 'your UnifiedPush app, from your server'
      : "your server's relay, which wakes WordPerch to check";
  @override
  bool get localReminders => true;
  @override
  bool get background => true;
  @override
  int get slackSeconds => Platform.isAndroid ? 600 : 0;
  @override
  Future<bool> allow() async =>
      await _bridge.invokeMethod<bool>('allow') == true;
  @override
  Future<void> show(String tag, String title, String body) => _bridge
      .invokeMethod<void>('show', {'id': tag, 'title': title, 'body': body});
  @override
  Future<void> reminders(List<int> times, String title, String body) =>
      _bridge.invokeMethod<void>('reminders', {
        'times': times,
        'title': title,
        'body': body,
      });
  @override
  Future<Json?> subscribe(Json config) async =>
      _bridge.invokeMapMethod<String, dynamic>('subscribe', config);
  @override
  Future<void> unsubscribe() => _bridge.invokeMethod<void>('unsubscribe');
  @override
  Future<void> watch(bool enabled) =>
      _bridge.invokeMethod<void>('background', enabled);
}
