import 'dart:ui' as ui;

import 'package:flutter/services.dart';

class Covers {
  final _cache = <int, Future<Uint8List>>{};
  final _sheets = <String, Future<ui.Image>>{};

  Future<Uint8List> get(int i) => _cache.putIfAbsent(i, () => _decode(i));

  Future<Uint8List> _decode(int i) async {
    if (i == 0) {
      return (await rootBundle.load(
        'assets/river-gate.jpg',
      )).buffer.asUint8List();
    }
    final path = i <= 6
        ? 'assets/library-review.jpg'
        : 'assets/more-jackets.jpg';
    final source = await _sheets.putIfAbsent(path, () async {
      final bytes = await rootBundle.load(path);
      final codec = await ui.instantiateImageCodec(
        bytes.buffer.asUint8List(),
        targetWidth: 1200,
      );
      try {
        return (await codec.getNextFrame()).image;
      } finally {
        codec.dispose();
      }
    });
    final slot = (i - 1) % 6;
    final w = source.width / 3, h = source.height / 2;
    final sourceRect = ui.Rect.fromLTWH(
      slot % 3 * w,
      slot ~/ 3 * h,
      w,
      h,
    ).deflate(2);
    final record = ui.PictureRecorder();
    ui.Canvas(record).drawImageRect(
      source,
      sourceRect,
      ui.Rect.fromLTWH(0, 0, w, h),
      ui.Paint(),
    );
    final picture = record.endRecording();
    final image = await picture.toImage(w.round(), h.round());
    try {
      return (await image.toByteData(
        format: ui.ImageByteFormat.png,
      ))!.buffer.asUint8List();
    } finally {
      picture.dispose();
      image.dispose();
    }
  }
}
