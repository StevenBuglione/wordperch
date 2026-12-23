import 'dart:io';

import 'package:path_provider/path_provider.dart';
import 'package:uuid/uuid.dart';

import 'book_files.dart';

class DeviceFiles implements BookFiles {
  DeviceFiles({Future<Directory>? support})
    : _support = support ?? getApplicationSupportDirectory();
  final Future<Directory> _support;

  Future<File> _file(String name) async {
    final path = fileName(name);
    final root = await _support;
    final dir = Directory('${root.path}/saved');
    await dir.create(recursive: true);
    return File('${dir.path}/$path');
  }

  @override
  Future<String?> read(String name) async {
    final file = await _file(name);
    return await file.exists() ? file.readAsString() : null;
  }

  @override
  Future<void> put(String name, String contents) async {
    final file = await _file(name);
    final next = File('${file.path}.${const Uuid().v4()}.part');
    try {
      await next.writeAsString(contents, flush: true);
      await next.rename(file.path);
    } finally {
      if (await next.exists()) await next.delete();
    }
  }

  @override
  Future<void> remove(String name) async {
    final file = await _file(name);
    if (await file.exists()) await file.delete();
  }

  Future<void> clear() async {
    final saved = Directory('${(await _support).path}/saved');
    if (await saved.exists()) await saved.delete(recursive: true);
  }
}
