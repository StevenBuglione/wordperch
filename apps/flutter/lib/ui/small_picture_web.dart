import 'dart:js_interop';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/painting.dart';
import 'package:web/web.dart' as web;

import 'small_picture.dart' as drawn;

Future<ByteData?> smallPicture(
  Object edition,
  ui.Image source,
  int width,
  int height,
) async {
  final still = source.clone();
  try {
    if (edition is MemoryImage) {
      final found = await _decoded(edition.bytes, width, height);
      if (found != null) return found;
    }
    return await drawn.smallPicture(edition, still, width, height);
  } finally {
    still.dispose();
  }
}

const _grain = 8;

Future<ByteData?> _decoded(Uint8List bytes, int width, int height) async {
  web.ImageBitmap? small;
  try {
    small = await web.window
        .createImageBitmap(
          web.Blob([bytes.toJS].toJS),
          web.ImageBitmapOptions(
            resizeWidth: width * _grain,
            resizeHeight: height * _grain,
            resizeQuality: 'high',
          ),
        )
        .toDart;
    final canvas = web.OffscreenCanvas(width * _grain, height * _grain);
    final context =
        canvas.getContext(
              '2d',
              web.CanvasRenderingContext2DSettings(willReadFrequently: true),
            )
            as web.OffscreenCanvasRenderingContext2D?;
    if (context == null) return null;
    context.drawImage(small, 0, 0);
    final seen = context
        .getImageData(0, 0, width * _grain, height * _grain)
        .data
        .toDart;
    return drawn.averaged(seen, width, height, _grain);
  } on Object {
    return null;
  } finally {
    small?.close();
  }
}
