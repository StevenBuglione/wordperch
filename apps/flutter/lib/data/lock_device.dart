import 'package:flutter/services.dart';

abstract interface class LockDevice {
  Future<Duration> uptime();
  Future<Uint8List> derive(String password, Uint8List salt, int rounds);
  Future<void> guard({required bool on, required int canvas});
  Future<void> reveal();
  Future<void> closed();
  Future<void> leave();
  Future<Map<String, String>> unsent();
  Future<void> erase();
  void listen(VoidCallback? front);
}

class PhoneLockDevice implements LockDevice {
  const PhoneLockDevice();
  static const channel = MethodChannel('wordperch/lock');

  @override
  Future<Duration> uptime() async =>
      Duration(milliseconds: (await channel.invokeMethod<int>('uptime'))!);

  @override
  Future<Uint8List> derive(String password, Uint8List salt, int rounds) async =>
      (await channel.invokeMethod<Uint8List>('derive', {
        'password': password,
        'salt': salt,
        'rounds': rounds,
      }))!;

  @override
  Future<void> guard({required bool on, required int canvas}) =>
      channel.invokeMethod<void>('guard', {'on': on, 'canvas': canvas});

  @override
  Future<void> reveal() => channel.invokeMethod<void>('reveal');

  @override
  Future<void> closed() => channel.invokeMethod<void>('closed');

  @override
  Future<void> leave() => channel.invokeMethod<void>('leave');

  @override
  Future<Map<String, String>> unsent() async =>
      await channel.invokeMapMethod<String, String>('unsent') ?? const {};

  @override
  Future<void> erase() => channel.invokeMethod<void>('erase');

  @override
  void listen(VoidCallback? front) => channel.setMethodCallHandler(
    front == null
        ? null
        : (call) async {
            if (call.method == 'front') front();
          },
  );
}
