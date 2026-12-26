import 'dart:convert';
import 'dart:typed_data';

import '../device_storage.dart';
import 'kept_covers_host.dart'
    if (dart.library.js_interop) 'kept_covers_web.dart'
    as host;

typedef KeptCover = ({String tag, Uint8List bytes});

abstract interface class KeptCovers {
  Future<KeptCover?> read(String book, String size);
  Future<void> keep(String book, String size, KeptCover cover);
  Future<void> drop(String book, String size);
  void close();
}

KeptCovers? keptCovers(String owner) =>
    DeviceStorage.ephemeral == null ? host.open(owner) : null;

Future<void> forgetKeptCovers({String? owner}) async {
  if (DeviceStorage.ephemeral == null) await host.forget(owner: owner);
}

Uint8List packedCover(KeptCover cover) =>
    (BytesBuilder(copy: false)
          ..add(ascii.encode('${cover.tag}\n${cover.bytes.length}\n'))
          ..add(cover.bytes))
        .takeBytes();

KeptCover? unpackedCover(Uint8List file) {
  final tagEnd = file.indexOf(10);
  final sizeEnd = tagEnd < 1 ? -1 : file.indexOf(10, tagEnd + 1);
  if (sizeEnd < 0) return null;
  final bytes = Uint8List.sublistView(file, sizeEnd + 1);
  final size = String.fromCharCodes(file, tagEnd + 1, sizeEnd);
  if (bytes.isEmpty || int.tryParse(size) != bytes.length) return null;
  return (tag: String.fromCharCodes(file, 0, tagEnd), bytes: bytes);
}
