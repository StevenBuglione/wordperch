@TestOn('browser')
library;

import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/opened_picture_web.dart';
import 'package:wordperch_playground/ui/sendable_picture.dart';

const _photo =
    '/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDABQODxIPDRQSEBIXFRQYHjIhHhwcHj0sLiQy'
    'SUBMS0dARkVQWnNiUFVtVkVGZIhlbXd7gYKBTmCNl4x9lnN+gXz/2wBDARUXFx4aHjsh'
    'ITt8U0ZTfHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8'
    'fHx8fHz/wAARCABaADwDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAT/xAAU'
    'EAEAAAAAAAAAAAAAAAAAAAAA/8QAFgEBAQEAAAAAAAAAAAAAAAAAAAQF/8QAFBEBAAAA'
    'AAAAAAAAAAAAAAAAAP/aAAwDAQACEQMRAD8AiAaCMAAAAAAAAAAAAAAAAAAAAAAAAAAA'
    'AAAAAAAAAAAAAAAAAAB//9k=';

Future<Uint8List> _drawn(int width, int height) async {
  final record = ui.PictureRecorder();
  ui.Canvas(record).drawRect(
    ui.Rect.fromLTWH(0, 0, width / 2, height / 2),
    ui.Paint()..color = const ui.Color(0xff3366aa),
  );
  final image = await record.endRecording().toImage(width, height);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  return bytes!.buffer.asUint8List();
}

Future<(int, int)> _size(Uint8List bytes) async {
  final codec = await ui.instantiateImageCodec(bytes);
  final image = (await codec.getNextFrame()).image;
  final size = (image.width, image.height);
  image.dispose();
  codec.dispose();
  return size;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('a small picture is sent as it is', () async {
    for (final picture in [await _drawn(60, 90), base64Decode(_photo)]) {
      expect(await sendablePicture(picture), picture);
    }
  });

  test('a large picture is made smaller and keeps its shape', () async {
    final sent = await sendablePicture(await _drawn(3200, 1600));
    expect(await _size(sent!), (1600, 800));
  });

  test('a file that is no picture is refused', () async {
    expect(await sendablePicture(Uint8List.fromList([1, 2, 3])), isNull);
  });

  test('a picture knows its size', () async {
    for (final picture in [await _drawn(60, 90), base64Decode(_photo)]) {
      expect(await pictureSize(picture), (width: 60, height: 90));
    }
  });
}
