import 'dart:convert';
import 'dart:typed_data';
import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart' show FontLoader;
import '../domain/reader_font.dart';
import 'api.dart';
import 'offline/font_cache.dart';

typedef RegisterFamily =
    Future<void> Function(String alias, List<Uint8List> faces);
Future<void> _register(String name, List<Uint8List> faces) async {
  final loader = FontLoader(name);
  for (final bytes in faces) {
    loader.addFont(Future.value(ByteData.sublistView(bytes)));
  }
  await loader.load();
}

class ReaderFonts {
  ReaderFonts(
    this.api,
    this.reader, {
    FontCache? cache,
    this.register = _register,
  }) : cache = api.isDisplay ? null : cache;
  final Api api;
  final String reader;
  final RegisterFamily register;
  final FontCache? cache;
  FontCatalog? catalog;
  final _loading = <String, Future<String?>>{};
  Future<FontCatalog>? _pending;
  Future<FontCatalog> ensure() => catalog != null
      ? Future.value(catalog)
      : _pending ??= refresh().whenComplete(() => _pending = null);
  Future<FontCatalog> refresh() async {
    try {
      return await _apply(await api.get(Operation.readerFonts));
    } on ApiFailure catch (e) {
      if (!e.unavailable) rethrow;
      final prior = catalog ?? await cache?.restore();
      if (prior == null) rethrow;
      return catalog = prior;
    }
  }

  Future<FontCatalog> _apply(Json raw) async {
    final next = FontCatalog(raw);
    catalog = next;
    await cache?.remember(raw, next);
    return next;
  }

  Future<void> upload(Uint8List bytes) async {
    if (bytes.length > FontCatalog.maxFileBytes) {
      throw const ApiFailure(413, 'font_too_large');
    }
    await api.call(
      Operation.addReaderFont,
      query: {'name': ''},
      fontFile: bytes,
    );
    await refresh();
  }

  Future<void> rename(String id, String family) async {
    final label = family.trim();
    if (label.isEmpty ||
        label.length > 80 ||
        RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(label)) {
      throw const ApiFailure(400, 'font_bad_name');
    }
    await _apply(
      await api.get(
        Operation.renameReaderFont,
        path: {'id': id},
        body: {'family': label},
      ),
    );
  }

  Future<void> remove(String id) async {
    await api.call(Operation.removeReaderFont, path: {'id': id});
    await refresh();
  }

  Future<String?> load(String choice) async {
    if (!choice.startsWith('font:')) return null;
    final list = await ensure();
    final resolved = list.current(choice);
    if (!resolved.startsWith('font:')) return null;
    final files = list.families[resolved.substring(5)];
    if (files == null) return null;
    final scope = [
      api.server.origin,
      reader,
      for (final f in files) [f.id, f.sha],
    ];
    final alias = 'wp-${sha256.convert(utf8.encode(jsonEncode(scope)))}';
    final pending = _loading.putIfAbsent(alias, () => _load(files, alias));
    try {
      return await pending;
    } catch (_) {
      _loading.removeWhere(
        (key, value) => key == alias && identical(value, pending),
      );
      rethrow;
    }
  }

  Future<String?> _load(List<ReaderFont> faces, String alias) async {
    final bytes = <Uint8List>[];
    for (final face in faces) {
      var data = await cache?.load(face);
      if (data == null) {
        final reply = await api.call(
          Operation.readerFontFile,
          path: {'id': face.id},
        );
        data = reply.bytes;
        if (!FontCache.valid(face, data)) {
          throw const ApiFailure(422, 'font_unreadable');
        }
        if (catalog?.faces.any((f) => f.id == face.id) == true) {
          await cache?.keep(face, data);
        }
      }
      bytes.add(data);
    }
    await register(alias, bytes);
    return alias;
  }
}
