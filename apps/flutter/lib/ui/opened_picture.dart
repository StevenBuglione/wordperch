import 'dart:typed_data';
import 'dart:ui' as ui;

typedef PictureSize = ({int width, int height});

Future<PictureSize> pictureSize(Uint8List bytes) async {
  final buffer = await ui.ImmutableBuffer.fromUint8List(bytes);
  ui.ImageDescriptor? seen;
  try {
    seen = await ui.ImageDescriptor.encoded(buffer);
    return (width: seen.width, height: seen.height);
  } finally {
    seen?.dispose();
    buffer.dispose();
  }
}

Future<Uint8List?> drawnPicture(Uint8List bytes, PictureSize size) async {
  ui.Codec? codec;
  ui.Image? image;
  try {
    codec = await ui.instantiateImageCodecWithSize(
      await ui.ImmutableBuffer.fromUint8List(bytes),
      getTargetSize: (_, _) =>
          ui.TargetImageSize(width: size.width, height: size.height),
    );
    image = (await codec.getNextFrame()).image;
    final drawn = await image.toByteData(format: ui.ImageByteFormat.png);
    return drawn?.buffer.asUint8List();
  } finally {
    image?.dispose();
    codec?.dispose();
  }
}
