import 'dart:math' as math;
import 'dart:typed_data';

import 'opened_picture.dart'
    if (dart.library.js_interop) 'opened_picture_web.dart';

const _most = 10 * 1024 * 1024;
const _longest = 1600;

Future<Uint8List?> sendablePicture(Uint8List bytes) async {
  try {
    final (:width, :height) = await pictureSize(bytes);
    final scale = _longest / math.max(width, height);
    if (scale >= 1 && bytes.length <= _most && _known(bytes)) return bytes;
    return await drawnPicture(bytes, (
      width: _part(width, scale),
      height: _part(height, scale),
    ));
  } on Object catch (_) {
    return null;
  }
}

int _part(int side, double scale) =>
    math.max(1, (side * math.min(scale, 1)).round());

bool _known(Uint8List bytes) {
  bool at(int start, List<int> marks) =>
      bytes.length >= start + marks.length &&
      marks.indexed.every((mark) => bytes[start + mark.$1] == mark.$2);
  return at(0, const [0xff, 0xd8, 0xff]) ||
      at(0, const [0x89, 0x50, 0x4e, 0x47]) ||
      at(0, 'RIFF'.codeUnits) && at(8, 'WEBP'.codeUnits);
}
