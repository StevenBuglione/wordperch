import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

typedef OpenedPicture = ({int width, int height, ui.Codec codec});

Future<OpenedPicture> openPicture(Uint8List bytes, {int? longest}) async {
  var width = 0, height = 0;
  final codec = await ui.instantiateImageCodecWithSize(
    await ui.ImmutableBuffer.fromUint8List(bytes),
    getTargetSize: (wide, high) {
      width = wide;
      height = high;
      final scale = longest == null ? 1.0 : longest / math.max(wide, high);
      return scale >= 1
          ? const ui.TargetImageSize()
          : ui.TargetImageSize(
              width: _part(wide, scale),
              height: _part(high, scale),
            );
    },
  );
  return (width: width, height: height, codec: codec);
}

Future<double> pictureShape(Uint8List bytes) async {
  final picture = await openPicture(bytes);
  picture.codec.dispose();
  return picture.width / picture.height;
}

int _part(int side, double scale) => math.max(1, (side * scale).round());
