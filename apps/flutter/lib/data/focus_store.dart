import 'dart:convert';

import 'package:crypto/crypto.dart';

import '../domain/focus_design.dart';
import 'device_storage.dart';
import 'native_settings.dart'
    if (dart.library.js_interop) 'web_settings.dart'
    as host;
import 'offline/storage.dart';

class FocusStore {
  FocusStore(Uri server, String reader)
    : key =
          'reader.focusStyle.${sha256.convert(utf8.encode(ownerKey(server, reader, display: false)))}',
      _device = DeviceStorage.ephemeral;
  final String key;
  final DeviceStorage? _device;
  Future<void>? _pending;
  bool available = true;
  Future<FocusCollection> read() async {
    await _pending;
    try {
      final data = await (_device?.read ?? host.read)([key]);
      return FocusCollection.read(data[key]);
    } on Object {
      available = false;
      return FocusCollection();
    }
  }

  Future<void> save(FocusCollection collection) {
    final changes = {key: collection.encode()};
    return _pending = (_pending ?? Future<void>.value()).then((_) async {
      try {
        await (_device?.write ?? host.write)(changes);
        available = true;
      } on Object {
        available = false;
      }
    });
  }
}
