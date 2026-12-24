import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:file_picker/file_picker.dart';
import 'package:path_provider/path_provider.dart';

import 'files.dart';

AddingFiles addingFiles(String owner) => DeviceAddingFiles(owner);

Future<Directory> _support(Future<Directory>? given) async => Directory(
  '${(await (given ?? getApplicationSupportDirectory())).path}/adding',
);

Future<void> forgetAddingFiles({Future<Directory>? support}) async {
  final room = await _support(support);
  if (await room.exists()) await room.delete(recursive: true);
}

class DeviceAddingFile implements AddingFile {
  const DeviceAddingFile(this.file, this.name, this.bytes);
  final File file;
  @override
  final String name;
  @override
  final int bytes;

  @override
  Future<Uint8List> part(int from, int to) async {
    try {
      final open = await file.open();
      try {
        await open.setPosition(from);
        final bytes = await open.read(to - from);
        if (bytes.length != to - from) throw const FileLost();
        return bytes;
      } finally {
        await open.close();
      }
    } on FileSystemException {
      throw const FileLost();
    }
  }

  @override
  Future<void> forget() async {
    try {
      await file.delete();
    } on FileSystemException {
      return;
    }
  }
}

class _KeptFile extends DeviceAddingFile {
  const _KeptFile(super.file, super.name, super.bytes);

  @override
  Future<void> forget() async {
    try {
      await file.parent.delete(recursive: true);
    } on FileSystemException {
      return;
    }
  }
}

class DeviceAddingFiles implements AddingFiles {
  DeviceAddingFiles(String owner, {Future<Directory>? support})
    : _given = support,
      _owner = '${sha256.convert(utf8.encode(owner))}'.substring(0, 24);
  final String _owner;
  final Future<Directory>? _given;
  static final _key = RegExp(r'^[A-Za-z0-9-]{8,64}$');

  Future<Directory> get _room async =>
      Directory('${(await _support(_given)).path}/$_owner');

  @override
  Future<List<AddingFile>> choose({bool several = true}) async {
    final picked = await FilePicker.platform.pickFiles(allowMultiple: several);
    return [
      for (final file in picked?.files ?? const <PlatformFile>[])
        if (file.path case final path?)
          DeviceAddingFile(File(path), file.name, file.size),
    ];
  }

  @override
  Future<AddingFile> keep(String key, AddingFile file) async {
    if (file is! DeviceAddingFile || !_key.hasMatch(key)) return file;
    final folder = Directory('${(await _room).path}/$key');
    final target = '${folder.path}/${file.name.replaceAll('/', '_')}';
    try {
      await folder.create(recursive: true);
      return _KeptFile(await _move(file.file, target), file.name, file.bytes);
    } on FileSystemException {
      return file;
    }
  }

  Future<File> _move(File from, String target) async {
    final copied = Platform.isIOS || Platform.isAndroid;
    if (copied) {
      try {
        return await from.rename(target);
      } on FileSystemException {
        final there = await from.copy(target);
        await from.delete();
        return there;
      }
    }
    return from.copy(target);
  }

  @override
  Future<Map<String, AddingFile>> kept() async {
    final found = <String, AddingFile>{};
    try {
      final room = await _room;
      if (!await room.exists()) return found;
      await for (final folder in room.list()) {
        if (folder is! Directory) continue;
        final file = (await folder.list().toList())
            .whereType<File>()
            .firstOrNull;
        final key = folder.uri.pathSegments.lastWhere((s) => s.isNotEmpty);
        if (file == null || !_key.hasMatch(key)) {
          await folder.delete(recursive: true);
          continue;
        }
        found[key] = _KeptFile(
          file,
          file.uri.pathSegments.last,
          await file.length(),
        );
      }
    } on FileSystemException {
      return found;
    }
    return found;
  }
}
