import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';

import '../domain/barrier.dart';
import 'reach.dart';

Reach create() => const DeviceReach();

typedef Resolve = Future<List<InternetAddress>> Function(String host);

class DeviceReach implements Reach {
  const DeviceReach({this.resolve = InternetAddress.lookup});
  static const channel = MethodChannel('wordperch/reach');
  static const patience = Duration(seconds: 3);
  static final _listening = <void Function()>{};
  final Resolve resolve;

  Future<List<List<int>>> _found(String host) async {
    try {
      return [
        for (final one in await resolve(host).timeout(patience)) one.rawAddress,
      ];
    } on SocketException catch (_) {
      return const [];
    }
  }

  @override
  Future<Barrier?> barrier(Uri server) async {
    if (ownDevice(server.host)) return null;
    try {
      final state = await channel
          .invokeMapMethod<String, Object?>('state')
          .timeout(patience);
      if (state == null) return null;
      final Standing now = (
        connected: state['connected'] == true,
        online: state['online'] == true,
        tailscale: state['tailscale'] == true,
        store: state['store'] == true,
        tunnels: [
          for (final one in state['tunnels'] as List? ?? const [])
            if (one is List<int>) one,
        ],
      );
      final found = now.connected
          ? await _found(server.host)
          : const <List<int>>[];
      return barrierTo(server.host, found, now);
    } on TimeoutException catch (_) {
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
    return null;
  }

  Future<void> _open(String place) async {
    try {
      await channel.invokeMethod<bool>(place);
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
  }

  @override
  Future<void> openTailscale() => _open('tailscale');

  @override
  Future<void> openStore() => _open('store');

  @override
  Future<void> openNetwork() => _open('network');

  @override
  void Function() listen(void Function() changed) {
    void heard() => changed();
    _listening.add(heard);
    channel.setMethodCallHandler((call) async {
      if (call.method != 'changed') return;
      for (final one in _listening.toList()) {
        one();
      }
    });
    return () {
      _listening.remove(heard);
      if (_listening.isEmpty) channel.setMethodCallHandler(null);
    };
  }
}
