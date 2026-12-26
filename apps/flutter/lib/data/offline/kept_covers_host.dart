import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:path_provider/path_provider.dart';

import 'kept_covers.dart';

KeptCovers? open(String owner) => CoverFolder(owner);

Future<void> forget({Future<Directory>? caches}) async {
  try {
    final all = await _all(caches);
    if (await all.exists()) await all.delete(recursive: true);
  } on Object catch (_) {}
}

Future<Directory> _all(Future<Directory>? caches) async => Directory(
  '${(await (caches ?? getApplicationCacheDirectory())).path}/covers',
);

String _name(String text) =>
    sha256.convert(utf8.encode(text)).toString().substring(0, 40);

class CoverFolder implements KeptCovers {
  CoverFolder(this.owner, {this.caches, this.most = 64 << 20});
  static const largest = 4 << 20;
  final String owner;
  final Future<Directory>? caches;
  final int most;
  final _sizes = <String, int>{};
  late final Future<Directory?> _folder = _open();
  Future<void> _tail = Future.value();
  bool _closed = false;

  Future<Directory?> _open() async {
    try {
      final all = await _all(caches);
      final mine = Directory('${all.path}/${_name(owner)}');
      if (await all.exists()) {
        await for (final other in all.list()) {
          if (other.path != mine.path) await other.delete(recursive: true);
        }
      }
      await mine.create(recursive: true);
      final found = <(DateTime, String, int)>[];
      await for (final file in mine.list()) {
        if (file.path.endsWith('.part')) {
          await file.delete();
          continue;
        }
        final about = await file.stat();
        found.add((about.modified, file.uri.pathSegments.last, about.size));
      }
      found.sort((a, b) => a.$1.compareTo(b.$1));
      _sizes.addEntries([
        for (final (_, name, size) in found) MapEntry(name, size),
      ]);
      return mine;
    } on Object catch (_) {
      return null;
    }
  }

  Future<T?> _try<T>(
    String book,
    String size,
    Future<T?> Function(File file, String name) work,
  ) async {
    final folder = await _folder;
    if (folder == null || _closed) return null;
    final name = _name('$size $book');
    try {
      return await work(File('${folder.path}/$name'), name);
    } on FileSystemException catch (_) {
      return null;
    }
  }

  Future<void> _inTurn(Future<void> Function() work) =>
      _tail = _tail.then((_) => work());

  @override
  Future<KeptCover?> read(String book, String size) => _try(book, size, (
    file,
    name,
  ) async {
    if (!_sizes.containsKey(name)) return null;
    final found = unpackedCover(await file.readAsBytes());
    if (found == null) {
      await drop(book, size);
      return null;
    }
    if (_sizes.remove(name) case final bytes?) _sizes[name] = bytes;
    unawaited(file.setLastModified(DateTime.now()).catchError((Object _) {}));
    return found;
  });

  @override
  Future<void> keep(String book, String size, KeptCover cover) => _inTurn(
    () => _try(book, size, (file, name) async {
      if (cover.bytes.isEmpty || cover.bytes.length > largest) return;
      final packed = packedCover(cover);
      final next = File('${file.path}.part');
      await next.writeAsBytes(packed);
      await next.rename(file.path);
      final _ = _sizes.remove(name);
      _sizes[name] = packed.length;
      var all = _sizes.values.fold(0, (sum, one) => sum + one);
      while (all > most && _sizes.length > 1) {
        final oldest = _sizes.keys.first;
        all -= _sizes.remove(oldest)!;
        await File('${file.parent.path}/$oldest').delete();
      }
    }),
  );

  @override
  Future<void> drop(String book, String size) => _inTurn(
    () => _try(book, size, (file, name) async {
      if (_sizes.remove(name) != null) await file.delete();
    }),
  );

  @override
  void close() => _closed = true;
}
