import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

final _pictures = Platform.environment['WORDPERCH_TEST_PICTURES'];

Future<void> takePicture(WidgetTester tester, String name) async {
  final folder = _pictures;
  if (folder == null) return;
  final view = tester.binding.renderViews.first;
  final layer = view.debugLayer! as OffsetLayer;
  await tester.runAsync(() async {
    final image = await layer.toImage(view.paintBounds);
    final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
    File('$folder/$name.png').writeAsBytesSync(bytes!.buffer.asUint8List());
  });
}
