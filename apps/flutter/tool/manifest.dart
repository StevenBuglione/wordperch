import 'package:wordperch_playground/catalog/tours.dart';
import 'package:wordperch_playground/catalog/stops.dart';
import 'dart:convert';
import 'package:wordperch_playground/presets.dart';

void main() {
  print(
    jsonEncode({
      'displays': {
        for (final d in Display.values) d.name: [d.label, d.w, d.h],
      },
      'groups': {
        for (final e in tours.entries)
          e.key:
              '${e.key.startsWith('note-') ? 'Notebook' : 'Ask'} · ${e.value.$1}',
        for (final dest in stops.keys) dest.name: dest.area.label,
      },
      'scenes': {
        for (final s in Scene.values) s.name: [s.label, s.image, s.hint],
        for (final e in stops.entries)
          e.key.name: [e.value.$1, '${e.value.$2}-dark', e.value.$3],
        for (final e in tours.entries) e.key: [e.value.$2, e.key, e.value.$2],
      },
      'frames': {
        for (final d in Display.values)
          d.name: {
            for (final dest in stops.keys)
              dest.name: frameFor(d, dest.name).name,
            for (final name in tours.keys) name: frameFor(d, name).name,
            for (final s in Scene.values) s.name: d.forScene(s).name,
          },
      },
    }),
  );
}
