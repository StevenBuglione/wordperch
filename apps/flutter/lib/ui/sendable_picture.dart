import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

const _most = 10 * 1024 * 1024;
const _longest = 1600;

Future<Uint8List?> sendablePicture(Uint8List bytes) async {
  if (bytes.length <= _most && _known(bytes)) return bytes;
  ui.Codec? codec;
  ui.Image? image;
  try {
    codec = await ui.instantiateImageCodecWithSize(
      await ui.ImmutableBuffer.fromUint8List(bytes),
      getTargetSize: _fitted,
    );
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

ui.TargetImageSize _fitted(int width, int height) {
  final scale = math.min(1, _longest / math.max(width, height));
  return ui.TargetImageSize(
    width: math.max(1, (width * scale).round()),
    height: math.max(1, (height * scale).round()),
  );
}

bool _known(Uint8List bytes) {
  bool at(int start, List<int> marks) =>
      bytes.length >= start + marks.length &&
      marks.indexed.every((mark) => bytes[start + mark.$1] == mark.$2);
  return at(0, const [0xff, 0xd8, 0xff]) ||
      at(0, const [0x89, 0x50, 0x4e, 0x47]) ||
      at(0, 'RIFF'.codeUnits) && at(8, 'WEBP'.codeUnits);
}
