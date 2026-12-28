import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import 'opened_picture.dart' show PictureSize;
import 'picture_check.dart';

Future<PictureSize> pictureSize(Uint8List bytes) =>
    _opened(bytes, (picture) async => _sizeOf(picture));

Future<Uint8List?> drawnPicture(Uint8List bytes, PictureSize size) =>
    _opened(bytes, (picture) async {
      final whole = _sizeOf(picture);
      if (pictureTooLarge(whole.width, whole.height)) return null;
      final canvas = _drawn(picture, size.width, size.height);
      final lost = pictureWasLost(
        _seen(_drawn(canvas, _glance, _glance)),
        _seen(_drawn(picture, _glance, _glance)),
      );
      if (lost) return null;
      final blob = Completer<web.Blob?>();
      void done(web.Blob? found) => blob.complete(found);
      canvas.toBlob(done.toJS, 'image/png');
      final bytes = await (await blob.future)?.arrayBuffer().toDart;
      return bytes?.toDart.asUint8List();
    });

const _glance = 16;

PictureSize _sizeOf(web.HTMLImageElement picture) =>
    (width: picture.naturalWidth, height: picture.naturalHeight);

Future<T> _opened<T>(
  Uint8List bytes,
  Future<T> Function(web.HTMLImageElement picture) use,
) async {
  final address = web.URL.createObjectURL(web.Blob([bytes.toJS].toJS));
  final picture = web.HTMLImageElement();
  try {
    final ready = Completer<void>();
    picture.onload = ((web.Event _) => ready.complete()).toJS;
    picture.onerror = ((JSAny _) {
      ready.completeError(const FormatException('Not a picture'));
    }).toJS;
    picture.src = address;
    await ready.future;
    return await use(picture);
  } finally {
    web.URL.revokeObjectURL(address);
  }
}

web.HTMLCanvasElement _drawn(web.CanvasImageSource from, int width, int high) {
  final canvas = web.HTMLCanvasElement()
    ..width = width
    ..height = high;
  _brush(canvas)
    ..imageSmoothingQuality = 'high'
    ..drawImage(from, 0, 0, width, high);
  return canvas;
}

List<int> _seen(web.HTMLCanvasElement canvas) =>
    _brush(canvas).getImageData(0, 0, canvas.width, canvas.height).data.toDart;

web.CanvasRenderingContext2D _brush(web.HTMLCanvasElement canvas) =>
    canvas.getContext('2d')! as web.CanvasRenderingContext2D;
