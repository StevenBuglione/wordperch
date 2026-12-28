import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'opened_picture.dart';

const _most = 10 * 1024 * 1024;
const _longest = 1600;

Future<Uint8List?> sendablePicture(Uint8List bytes) async {
  ui.Codec? codec;
  ui.Image? image;
  try {
    final picture = await openPicture(bytes, longest: _longest);
    codec = picture.codec;
    final fits = math.max(picture.width, picture.height) <= _longest;
    if (fits && bytes.length <= _most && _known(bytes)) return bytes;
    image = (await codec.getNextFrame()).image;
    final drawn = await image.toByteData(format: ui.ImageByteFormat.png);
    return drawn?.buffer.asUint8List();
  } on Object catch (_) {
    return null;
  } finally {
    image?.dispose();
    codec?.dispose();
  }
}

bool _known(Uint8List bytes) {
  bool at(int start, List<int> marks) =>
      bytes.length >= start + marks.length &&
      marks.indexed.every((mark) => bytes[start + mark.$1] == mark.$2);
  return at(0, const [0xff, 0xd8, 0xff]) ||
      at(0, const [0x89, 0x50, 0x4e, 0x47]) ||
      at(0, 'RIFF'.codeUnits) && at(8, 'WEBP'.codeUnits);
}
