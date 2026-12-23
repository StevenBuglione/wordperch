import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:path_provider/path_provider.dart';

import 'store.dart';

const mostKept = 250 * 1024;

class PlatformReports implements ReportStore {
  PlatformReports({Future<Directory> Function()? support})
    : _support = support ?? getApplicationSupportDirectory;
  final Future<Directory> Function() _support;

  Future<Directory> _folder() async =>
      Directory('${(await _support()).path}/diagnostics');

  Future<File> _file(String owner) async => File(
    '${(await _folder()).path}/${sha256.convert(utf8.encode(owner))}.json',
  );

  @override
  Future<String?> read(String owner) async {
    final file = await _file(owner);
    return await file.exists() ? file.readAsString() : null;
  }

  @override
  Future<void> write(String owner, String? saved) async {
    final file = await _file(owner);
    if (saved == null) {
      if (await file.exists()) await file.delete();
      return;
    }
    await file.parent.create(recursive: true);
    final next = File('${file.path}.part');
    await next.writeAsString(saved, flush: true);
    await next.rename(file.path);
  }

  Future<void> clear() async {
    final folder = await _folder();
    if (await folder.exists()) await folder.delete(recursive: true);
  }
}
