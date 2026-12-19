import 'dart:convert';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

import '../../domain/reader_font.dart';
import '../api.dart';
import '../api/models.g.dart' show ReaderFonts;
import 'book_files.dart';
import 'storage.dart';

class FontCache {
  const FontCache(this.reader, this.store, this.files);
  final String reader;
  final QueueStore store;
  final BookFiles files;
  String get _list => 'fonts-$reader.json';
  String get _key => 'fonts.kept.$reader';
  Future<FontCatalog?> restore() async {
    try {
      final data = await files.read(_list);
      return data == null
          ? null
          : FontCatalog(ReaderFonts.fromJson(jsonDecode(data) as Json));
    } on Object catch (_) {
      return null;
    }
  }

  Future<void> _update(void Function(Set<String>) change) async {
    await store.access([_key], (bucket) {
      final ids = (bucket[_key] ?? '')
          .split(',')
          .where((id) => RegExp(r'^font-[a-zA-Z0-9_-]{16}$').hasMatch(id))
          .toSet();
      change(ids);
      bucket[_key] = (ids.toList()..sort()).join(',');
    });
  }

  Future<void> remember(ReaderFonts raw, FontCatalog catalog) async {
    final active = catalog.faces.map((face) => face.id).toSet();
    try {
      await files.put(_list, jsonEncode(raw.toJson()));
      final deleted = <String>{};
      await _update((ids) {
        deleted.addAll(ids.difference(active));
        ids.retainAll(active);
      });
      for (final id in deleted) {
        await files.remove('$id.font');
      }
    } on Object catch (_) {}
  }

  static bool valid(ReaderFont face, Uint8List data) =>
      data.length == face.size && sha256.convert(data).toString() == face.sha;
  Future<Uint8List?> load(ReaderFont face) async {
    try {
      final encoded = await files.read('${face.id}.font');
      if (encoded != null) {
        final bytes = base64Decode(encoded);
        if (valid(face, bytes)) return bytes;
      }
    } on Object catch (_) {}
    return null;
  }

  Future<void> keep(ReaderFont face, Uint8List bytes) async {
    try {
      await files.put('${face.id}.font', base64Encode(bytes));
      await _update((ids) => ids.add(face.id));
    } on Object catch (_) {}
  }
}
