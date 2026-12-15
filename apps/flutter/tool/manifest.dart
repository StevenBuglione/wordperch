import 'dart:convert';
import 'package:wordperch_playground/presets.dart';

void main() {
  print(
    jsonEncode({
      'displays': {
        for (final d in Display.values) d.name: [d.label, d.w, d.h],
      },
      'scenes': {
        for (final s in Scene.values) s.name: [s.label, s.image, s.hint],
      },
      'frames': {
        for (final d in Display.values)
          d.name: {for (final s in Scene.values) s.name: d.forScene(s).name},
      },
    }),
  );
}
