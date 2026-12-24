import 'dart:math' as math;
import 'dart:typed_data';

import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'page_measure.dart';
import 'phone_tour.dart';

double _contrast(Color a, Color b) {
  final x = a.computeLuminance(), y = b.computeLuminance();
  return (math.max(x, y) + .05) / (math.min(x, y) + .05);
}

Iterable<Element> _hints(WidgetTester tester) sync* {
  final named = {
    for (final field in tester.widgetList<TextField>(find.byType(TextField)))
      if (field.controller?.text.isEmpty ?? true) ?field.decoration?.hintText,
    for (final field in tester.widgetList<CupertinoTextField>(
      find.byType(CupertinoTextField),
    ))
      if (field.controller?.text.isEmpty ?? true) ?field.placeholder,
    'Write a thought or add a #tag',
    'Why does it matter?',
  };
  for (final element in find.byType(RichText).evaluate()) {
    final words = (element.widget as RichText).text.toPlainText();
    if (words.trim().isEmpty || !named.contains(words)) continue;
    if (!(ModalRoute.of(element)?.isCurrent ?? true)) continue;
    final inField =
        element.findAncestorWidgetOfExactType<TextField>() != null ||
        element.findAncestorWidgetOfExactType<CupertinoTextField>() != null ||
        words.startsWith('Write a thought') ||
        words.startsWith('Why does it');
    if (inField) yield element;
  }
}

Color? _inkOf(InlineSpan span) {
  Color? ink;
  span.visitChildren((child) {
    ink = child.style?.color ?? ink;
    return true;
  });
  return ink ?? span.style?.color;
}

int _near(int pixel) => pixel & 0xf8f8f800;

Future<Color> _behind(PhoneTour tour, Rect place, Color ink) async {
  final view = tour.tester.binding.renderViews.first;
  final layer = view.debugLayer! as OffsetLayer;
  late ByteData data;
  late int width;
  await tour.tester.runAsync(() async {
    final picture = await layer.toImage(Offset.zero & view.size);
    width = picture.width;
    data = (await picture.toByteData())!;
    picture.dispose();
  });
  final written = _near(ink.toARGB32() << 8 & 0xffffffff);
  final grounds = <int, Map<int, int>>{};
  final area = place.intersect(Offset.zero & view.size);
  for (var y = area.top.ceil(); y < area.bottom.floor(); y++) {
    for (var x = area.left.ceil(); x < area.right.floor(); x++) {
      final pixel = data.getUint32((y * width + x) * 4);
      if (_near(pixel) == written) continue;
      final same = grounds[_near(pixel)] ??= {};
      same[pixel] = (same[pixel] ?? 0) + 1;
    }
  }
  int sum(Map<int, int> same) => same.values.fold(0, (a, b) => a + b);
  final widest = grounds.values.reduce((a, b) => sum(b) > sum(a) ? b : a);
  final most = widest.entries.reduce((a, b) => b.value > a.value ? b : a).key;
  return Color(0xff000000 | most >> 8);
}

Future<int> checkHints(PhoneTour tour, String page) async {
  final screen = Offset.zero & tour.tester.view.physicalSize;
  var seen = 0;
  for (final hint in _hints(tour.tester).toList()) {
    final place = placeOf(hint);
    if (place == null || place.isEmpty) continue;
    if (!screen.contains(place.center)) continue;
    seen++;
    final words = (hint.widget as RichText).text;
    final name = '$page: “${words.toPlainText()}”';
    final ink = _inkOf(words)!;
    expect(ink, Tones.of(hint).phoneHint, reason: name);
    final ground = await _behind(tour, place, ink);
    expect(
      _contrast(ink, ground),
      greaterThanOrEqualTo(4.5),
      reason: '$name is $ink on $ground',
    );
  }
  return seen;
}
