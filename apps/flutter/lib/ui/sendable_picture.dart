import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

const _most = 10 * 1024 * 1024;
const _longest = 1600;

Future<Uint8List?> sendablePicture(Uint8List bytes) async {
  ui.ImageDescriptor? seen;
  ui.Codec? codec;
  ui.Image? image;
  try {
    seen = await ui.ImageDescriptor.encoded(
      await ui.ImmutableBuffer.fromUint8List(bytes),
    );
    final scale = _longest / math.max(seen.width, seen.height);
    if (scale >= 1 && bytes.length <= _most && _known(bytes)) return bytes;
    codec = await seen.instantiateCodec(
      targetWidth: scale < 1 ? _part(seen.width, scale) : null,
      targetHeight: scale < 1 ? _part(seen.height, scale) : null,
    );
    image = (await codec.getNextFrame()).image;
    final drawn = await image.toByteData(format: ui.ImageByteFormat.png);
    return drawn?.buffer.asUint8List();
  } on Object catch (_) {
    return null;
  } finally {
    image?.dispose();
    codec?.dispose();
    seen?.dispose();
  }
}

int _part(int side, double scale) => math.max(1, (side * scale).round());

bool _known(Uint8List bytes) {
  bool at(int start, List<int> marks) =>
      bytes.length >= start + marks.length &&
      marks.indexed.every((mark) => bytes[start + mark.$1] == mark.$2);
  return at(0, const [0xff, 0xd8, 0xff]) ||
      at(0, const [0x89, 0x50, 0x4e, 0x47]) ||
      at(0, 'RIFF'.codeUnits) && at(8, 'WEBP'.codeUnits);
}
