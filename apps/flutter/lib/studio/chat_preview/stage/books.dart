import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart' show listEquals;
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';

typedef _Cloth = ({String title, String author, Color cloth, Color foil});

const _cloths = <String, _Cloth>{
  'origin': (
    title: 'On the Origin of Species',
    author: 'Charles Darwin',
    cloth: Color(0xff1f4a35),
    foil: Color(0xffe0b565),
  ),
  'candle': (
    title: 'The Chemical History of a Candle',
    author: 'Michael Faraday',
    cloth: Color(0xff5a2418),
    foil: Color(0xfff0a94e),
  ),
};

CatalogBook? stageBook(String id) => switch (_cloths[id]) {
  final cloth? => CatalogBook.fromJson({
    'id': id,
    'title': cloth.title,
    'author': cloth.author,
    'library': 'Stories',
    'chapter': 3,
    'chapters': 14,
    'progressPercent': 22,
    'status': 'reading',
  }),
  _ => null,
};

Future<Uint8List?> stageCover(String path) async {
  final id = path.split('/').elementAtOrNull(1);
  final own = _cloths[id];
  if (own == null || !path.endsWith('/cover')) return null;
  const size = Size(420, 630);
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder);
  final line = Paint()
    ..style = PaintingStyle.stroke
    ..strokeWidth = 3
    ..color = own.foil;
  canvas
    ..drawRect(Offset.zero & size, Paint()..color = own.cloth)
    ..drawRect((Offset.zero & size).deflate(26), line);
  void write(String words, double top, double tall, FontWeight weight) {
    TextPainter(
        text: TextSpan(
          text: words,
          style: TextStyle(
            fontFamily: 'Newsreader',
            fontSize: tall,
            height: 1.08,
            fontWeight: weight,
            color: own.foil,
          ),
        ),
        textAlign: TextAlign.center,
        textDirection: TextDirection.ltr,
      )
      ..layout(minWidth: 316, maxWidth: 316)
      ..paint(canvas, Offset(52, top));
  }

  write(own.title, 104, 54, FontWeight.w600);
  write(own.author, 520, 27, FontWeight.w500);
  final image = await recorder.endRecording().toImage(420, 630);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  return bytes!.buffer.asUint8List();
}

http.BaseRequest standIn(http.BaseRequest request) {
  final parts = [
    for (final part in request.url.pathSegments)
      _cloths.containsKey(part) ? 'test' : part,
  ];
  if (listEquals(parts, request.url.pathSegments)) return request;
  final own = http.Request(
    request.method,
    request.url.replace(pathSegments: parts),
  )..headers.addAll(request.headers);
  if (request is http.Request) own.bodyBytes = request.bodyBytes;
  return own;
}
