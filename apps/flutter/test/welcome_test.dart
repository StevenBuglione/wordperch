import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/device_style.dart';

import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

class _Preferences {
  final saved = <String, String>{};
  Future<ReadingSettings> open([String? book, String? reader]) =>
      ReadingSettings.open(
        book,
        reader: reader,
        read: (keys) async => {
          for (final k in keys)
            if (saved.containsKey(k)) k: saved[k]!,
        },
        write: (delta) async {
          for (final e in delta.entries) {
            if (e.value == null) {
              saved.remove(e.key);
            } else {
              saved[e.key] = e.value!;
            }
          }
        },
      );
}

void main() {
  test(
    'stored mode keys preserve device, book and reader boundaries',
    () async {
      final data = _Preferences();
      data.saved.addAll({
        'mode': 'PAPER',
        'welcomed': '1',
        'reader.way': 'listen',
        'reader.mode.r1.b': 'focus',
        'reader.mode.r2.b': 'unknown',
      });
      final global = await data.open();
      expect(global.way, ReadingWay.listen);
      expect(global.appearance, Appearance.paper);
      expect(global.welcomed, isTrue);
      final local = await data.open('b', 'r1');
      expect(local.way, ReadingWay.focus);
      expect((await data.open('b', 'r2')).way, ReadingWay.listen);
      expect((await data.open('a', 'r1')).way, ReadingWay.listen);
      local.chooseWay(ReadingWay.page);
      await local.flush();
      expect(data.saved['reader.mode.r1.b'], 'read');
      expect(data.saved['reader.way'], 'listen');
      global.chooseWay(ReadingWay.focus);
      await global.flush();
      expect((await data.open('b', 'r1')).way, ReadingWay.page);
      expect((await data.open('b', 'r2')).way, ReadingWay.focus);
    },
  );
  for (final display in Display.values) {
    testWidgets('welcome and device preferences on ${display.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(display.w, display.h);
      addTearDown(t.view.reset);
      final data = _Preferences();
      Future<void> launch() async {
        final style = DeviceStyle(await data.open());
        await t.pumpWidget(
          ReaderApplication(
            fixture(tv: display == Display.tv),
            style: style,
            key: UniqueKey(),
          ),
        );
        await t.pumpAndSettle();
      }

      await launch();
      if (display == Display.tv) {
        expect(find.text('Start reading'), findsNothing);
        expect(button('Continue reading'), findsOneWidget);
        expect(data.saved, isEmpty);
        return;
      }
      expect(find.text('Welcome, Reader'), findsOneWidget);
      Future<void> select(String label) async {
        final item = find.text(label);
        await t.ensureVisible(item);
        await t.pumpAndSettle();
        await t.tap(item);
        await t.pumpAndSettle();
      }

      await select('Listen');
      await select('High contrast');
      await select('Paper');
      await select('Larger');
      expect(data.saved['mode'], 'PAPER');
      expect(data.saved['reader.way'], 'listen');
      expect(data.saved['reader.textScale'], '1.35');
      expect(find.text('The Lantern'), findsNothing);
      expect(Tones.of(t.element(find.text('Start reading'))), Tones.paper);
      await select('Start reading');
      expect(button('Library'), findsOneWidget);
      expect(data.saved['welcomed'], '1');
      await launch();
      expect(find.text('Welcome, Reader'), findsNothing);
      expect(button('Library'), findsOneWidget);
      expect(Tones.of(t.element(button('Library'))), Tones.paper);
    });
  }
}
