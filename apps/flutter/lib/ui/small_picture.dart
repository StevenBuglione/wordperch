import 'dart:typed_data';
import 'dart:ui' as ui;

Future<ByteData?> smallPicture(
  Object edition,
  ui.Image source,
  int width,
  int height,
) async {
  final recorder = ui.PictureRecorder();
  ui.Canvas(recorder).drawImageRect(
    source,
    ui.Rect.fromLTWH(0, 0, source.width.toDouble(), source.height.toDouble()),
    ui.Rect.fromLTWH(0, 0, width.toDouble(), height.toDouble()),
    ui.Paint()..filterQuality = ui.FilterQuality.medium,
  );
  final drawn = recorder.endRecording();
  ui.Image? small;
  try {
    small = await drawn.toImage(width, height);
    return await small.toByteData(format: ui.ImageByteFormat.rawStraightRgba);
  } on Exception {
    return null;
  } finally {
    small?.dispose();
    drawn.dispose();
  }
}

ByteData averaged(List<int> rgba, int width, int height, int grain) {
  final found = ByteData(width * height * 4);
  for (var y = 0; y < height; y++) {
    for (var x = 0; x < width; x++) {
      for (var part = 0; part < 4; part++) {
        var sum = 0;
        for (var i = 0; i < grain * grain; i++) {
          final row = y * grain + i ~/ grain, column = x * grain + i % grain;
          sum += rgba[(row * width * grain + column) * 4 + part];
        }
        found.setUint8(
          (y * width + x) * 4 + part,
          (sum / (grain * grain)).round(),
        );
      }
    }
  }
  return found;
}
