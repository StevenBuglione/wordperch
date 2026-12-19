import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

import 'sample_books.dart';

class PrintedSamples {
  final _pages = <int, Future<Uint8List>>{};
  Future<http.Response> reply(String path, String layout) async {
    final comic = layout == 'comic';
    final pdf = layout == 'pdf';
    if (path.endsWith('/pages')) {
      return http.Response(
        jsonEncode({
          'pages': [
            for (int i = 0; i < 3; i++)
              {'href': 'abc'[i], 'offset': 0, 'width': 600, 'height': 900},
          ],
          'widths': [600, 1200],
          'comic': comic,
          'text': pdf,
        }),
        200,
      );
    }
    if (path.endsWith('/words')) {
      return http.Response(jsonEncode({'href': 'a', 'words': <Object>[]}), 200);
    }
    final n = int.tryParse(path.split('/').last) ?? 0;
    if (n < 1 || n > 3) return http.Response('', 404);
    return http.Response.bytes(
      await _pages.putIfAbsent(n, () => _paint(n, comic)),
      200,
      headers: {'Content-Type': 'image/png'},
    );
  }

  Future<Uint8List> _paint(int n, bool comic) async {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder)..scale(2);
    const paper = Color(0xfff8f3e8), ink = Color(0xff192634);
    canvas.drawColor(paper, BlendMode.src);
    void write(String s, double y, double size, {bool centered = false}) {
      final painter = TextPainter(
        text: TextSpan(
          text: s,
          style: TextStyle(
            color: ink,
            fontFamily: 'Newsreader',
            fontSize: size,
            height: 1.42,
          ),
        ),
        textDirection: TextDirection.ltr,
        textAlign: centered ? TextAlign.center : TextAlign.start,
      )..layout(minWidth: 480, maxWidth: 480);
      painter.paint(canvas, Offset(60, y));
      painter.dispose();
    }

    final book = fixtureBooks.first;
    write(book.title.toUpperCase(), 34, 16, centered: true);
    final chapter = ['The crossing', 'The map room', 'The last ferry'][n - 1];
    if (comic) {
      for (var i = 0; i < 3; i++) {
        final j = i + 3 * (n - 1);
        canvas.save();
        canvas.translate(42, 76 + i * 259);
        canvas.clipRect(const Rect.fromLTWH(0, 0, 516, 240));
        canvas.drawColor(
          [
            const Color(0xff31566f),
            const Color(0xffdb885c),
            const Color(0xff79939a),
          ][(i + n) % 3],
          BlendMode.src,
        );
        canvas.drawCircle(
          Offset(370 - j * 26, 84 + j * 8),
          52,
          Paint()..color = const Color(0xffffe7ad),
        );
        final paint = Paint()..color = ink;
        for (var k = 0; k < 22; k++) {
          final x = (k * 43 - j * 31) % 620 - 46.0;
          canvas.drawRect(
            Rect.fromLTWH(x, 158 - ((k * 41) % 80), 36, 92),
            paint,
          );
        }
        canvas.drawRect(
          const Rect.fromLTWH(0, 154, 516, 90),
          Paint()..color = const Color(0xff1d3f53),
        );
        for (var k = 0; k < 12; k++) {
          canvas.drawRect(
            Rect.fromLTWH(330 - j * 26 + (k * 31) % 60, 161 + k * 7, 53, 2),
            Paint()..color = paper.withValues(alpha: .55),
          );
        }
        canvas.translate(53.0 + j * 29, 181);
        canvas.drawPath(
          Path()
            ..moveTo(0, 0)
            ..lineTo(144, 0)
            ..lineTo(114, 26)
            ..lineTo(23, 26)
            ..close(),
          paint,
        );
        canvas.drawRect(const Rect.fromLTWH(36, -32, 76, 36), paint);
        canvas.drawRect(
          const Rect.fromLTWH(90, -21, 14, 14),
          Paint()..color = paper,
        );
        canvas.restore();
      }
      canvas.drawRect(
        const Rect.fromLTWH(51, 91, 214, 47),
        Paint()..color = paper,
      );
      write(chapter, 97, 24);
    } else {
      write(chapter, 118, 42, centered: true);
      write(
        '${book.line} The old iron key was still cold. Mara held it close as she walked down the path to the water. A single lamp moved between the windows of the house on the far bank.\n\nShe had drawn the coastline from memory so many times that the curves felt like handwriting. Only the river had changed. It was wider now, and the little bridge had gone.\n\n“Who has the other map?” she asked. Jory looked up from the ferry steps. For a moment the only sound was the water moving under the boards.',
        226,
        24,
      );
    }
    write('$n', 855, 17, centered: true);
    final picture = recorder.endRecording();
    final image = await picture.toImage(1200, 1800);
    picture.dispose();
    try {
      return (await image.toByteData(
        format: ui.ImageByteFormat.png,
      ))!.buffer.asUint8List();
    } finally {
      image.dispose();
    }
  }
}
