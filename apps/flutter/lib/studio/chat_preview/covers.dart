import 'dart:typed_data';
import 'dart:ui' as ui;

const previewCovers = <String, List<int>>{
  'white': [0xfffdfdfb, 0xfff4f2ea],
  'black': [0xff050506, 0xff121214],
  'yellow': [0xffffe600, 0xfffff27a],
  'red': [0xffd4001a, 0xff5a0010],
  'neon': [0xffff2bd6, 0xff18f0ff],
  'grey': [0xff8a8a8c, 0xffb4b4b6],
};

Future<Uint8List?> previewCover(String? name) async {
  final colors = previewCovers[name];
  if (colors == null) return null;
  const size = ui.Size(480, 720);
  final recorder = ui.PictureRecorder();
  final canvas = ui.Canvas(recorder);
  final first = ui.Color(colors.first), last = ui.Color(colors.last);
  canvas
    ..drawRect(ui.Offset.zero & size, ui.Paint()..color = first)
    ..drawRect(
      const ui.Rect.fromLTWH(0, 460, 480, 260),
      ui.Paint()..color = last,
    )
    ..drawCircle(const ui.Offset(240, 280), 110, ui.Paint()..color = last);
  final image = await recorder.endRecording().toImage(480, 720);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  return bytes?.buffer.asUint8List();
}
