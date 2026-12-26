import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:path_provider/path_provider.dart';
import 'package:uuid/uuid.dart';

import '../native_settings.dart' as host;
import 'sound_carrier.dart';
import 'sound_files.dart';

SoundFiles? deviceSounds() =>
    Platform.isIOS || Platform.isAndroid ? DeviceSounds() : null;

class DeviceSounds implements SoundFiles {
  DeviceSounds({
    Future<Directory>? support,
    this.leaveOutOfBackup,
    SoundCarrier? carrier,
  }) : _support = support ?? getApplicationSupportDirectory(),
       _carrier = carrier ?? deviceCarrier();
  final SoundCarrier? _carrier;
  final Future<Directory> _support;
  final Future<void> Function(String path)? leaveOutOfBackup;

  late final Future<Directory> _root = _opened();
  Future<Directory> _opened() async {
    final root = Directory('${(await _support).path}/recordings');
    await root.create(recursive: true);
    await (leaveOutOfBackup ?? host.leaveOutOfBackup)(root.path);
    return root;
  }

  Future<Directory> _folder(String recording) async =>
      Directory('${(await _root).path}/${soundFolder(recording)}');

  Future<File> _file(String recording, String name) async =>
      File('${(await _folder(recording)).path}/${soundName(name)}');

  @override
  Future<int> length(String recording, String name) async {
    final file = await _file(recording, name);
    return await file.exists() ? file.length() : 0;
  }

  @override
  Future<Uint8List> read(
    String recording,
    String name,
    int from,
    int count,
  ) async {
    final open = await (await _file(recording, name)).open();
    try {
      final left = math.max(0, await open.length() - from);
      await open.setPosition(from);
      return await open.read(math.min(count, left));
    } finally {
      await open.close();
    }
  }

  @override
  Future<void> add(
    String recording,
    String name,
    int from,
    Uint8List bytes,
  ) async {
    final file = await _file(recording, name);
    await file.parent.create(recursive: true);
    final open = await file.open(mode: FileMode.append);
    try {
      if (await open.length() != from) await open.truncate(from);
      await open.setPosition(from);
      await open.writeFrom(bytes);
      await open.flush();
    } finally {
      await open.close();
    }
  }

  @override
  Future<void> put(String recording, String name, Uint8List bytes) async {
    final file = await _file(recording, name);
    await file.parent.create(recursive: true);
    final next = File('${file.path}.${const Uuid().v4()}.part');
    try {
      await next.writeAsBytes(bytes, flush: true);
      await next.rename(file.path);
    } finally {
      if (await next.exists()) await next.delete();
    }
  }

  @override
  Future<void> remove(String recording, [String? name]) async {
    if (name == null) await _carrier?.stop(soundFolder(recording));
    final FileSystemEntity gone = name == null
        ? await _folder(recording)
        : await _file(recording, name);
    if (await gone.exists()) await gone.delete(recursive: true);
  }

  Future<void> clear() async {
    await _carrier?.stop();
    final root = Directory('${(await _support).path}/recordings');
    if (await root.exists()) await root.delete(recursive: true);
  }
}
