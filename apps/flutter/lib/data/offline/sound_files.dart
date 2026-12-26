import 'dart:typed_data';

import '../device_storage.dart';
import 'sound_files_host.dart'
    if (dart.library.js_interop) 'sound_files_web.dart'
    as disk;

abstract interface class SoundFiles {
  Future<int> length(String recording, String name);
  Future<Uint8List> read(String recording, String name, int from, int count);
  Future<void> add(String recording, String name, int from, Uint8List bytes);
  Future<void> put(String recording, String name, Uint8List bytes);
  Future<void> remove(String recording, [String? name]);
}

SoundFiles? deviceSounds() =>
    DeviceStorage.ephemeral == null ? disk.deviceSounds() : null;

String soundFolder(String recording) {
  if (!RegExp(r'^[a-zA-Z0-9_-]{1,186}$').hasMatch(recording)) {
    throw ArgumentError('Invalid recording');
  }
  return recording;
}

String soundName(String name) {
  if (!RegExp(r'^(\d{1,6}|details|cover)$').hasMatch(name)) {
    throw ArgumentError('Invalid recording file');
  }
  return name;
}
