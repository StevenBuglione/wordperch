import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/accessibility.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/device_style.dart';

void main() {
  testWidgets('focused controls accept browser Enter and Space once each', (
    t,
  ) async {
    var presses = 0;
    final focus = FocusNode();
    addTearDown(focus.dispose);
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: action('Open', null, () => presses++, focusNode: focus),
        ),
      ),
    );
    focus.requestFocus();
    await t.pumpAndSettle();
    expect(focus.hasPrimaryFocus, isTrue);
    Actions.invoke(focus.context!, const ButtonActivateIntent());
    expect(presses, 1);
    Actions.invoke(focus.context!, const ActivateIntent());
    expect(presses, 2);
  });

  test(
    'Focus pace and font use stored device defaults, the ceiling also limits subsequent books',
    () async {
      final kept = <String, String>{};
      Future<ReadingSettings> open(String id) => ReadingSettings.open(
        id,
        read: (keys) async => {
          for (final k in keys)
            if (kept.containsKey(k)) k: kept[k]!,
        },
        write: (items) async {
          for (final k in items.keys) {
            if (items[k] != null) kept[k] = items[k]!;
          }
        },
      );
      final look = await open('b');
      expect(look.speed, 350);
      expect(look.speeds, [250, 300, 350, 400, 500, 600]);
      expect(look.focusSerif, isFalse);
      expect(look.enabled('follow'), isTrue);
      look.set('focusTop', '250');
      await look.flush();
      expect(kept['reader.focusWpm'], '250');
      look.set('letters', 'tight');
      look.set('words', '0.35');
      look.toggle('detail', true);
      look.toggle('ring', true);
      look.toggle('follow', false);
      expect(look.letters, -.02);
      expect(look.wordSpace, .35);
      expect(() => look.toggle('cookies', true), throwsArgumentError);
      await look.flush();
      final next = await open('c');
      expect(next.speed, 250);
      expect(next.speeds, [250]);
      expect(next.letters, 0);
      expect(next.wordSpace, 0);
      expect(next.enabled('detail'), isTrue);
      expect(next.enabled('ring'), isTrue);
      expect(next.enabled('follow'), isFalse);
    },
  );
  test('the full spoken description stays inside the visible selection', () {
    final marks = ChapterStyle(
      'A silver bird.',
      [],
      href: 'c',
      annotations: [
        Annotation.fromJson({
          'id': 'n',
          'bookId': 'b',
          'href': 'c',
          'start': 2,
          'end': 13,
          'quote': 'silver bird',
          'body': 'private note',
        }),
      ],
    );
    expect(marks.highlighted(0, 1, full: true), isNull);
    expect(marks.highlighted(0, 8, full: true), 'Highlighted: silver');
    expect(marks.highlighted(0, 14, full: false), 'Highlighted');
  });
  for (final d in Display.values) {
    testWidgets('accessibility and inherited options on ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final look = await ReadingSettings.open(
        null,
        read: (_) async => {
          'a11y.solid': 'on',
          'a11y.ring': 'bold',
          'a11y.motion': 'on',
          'a11y.bold': 'on',
        },
        write: (_) async {},
      );
      final style = DeviceStyle(look);
      addTearDown(style.dispose);
      await t.pumpWidget(
        MaterialApp(
          home: StyleScope(
            style,
            child: const AccessibleInterface(AccessibilityPage()),
          ),
        ),
      );
      await t.pumpAndSettle();
      final c = t.element(find.byType(AccessibilityPage));
      expect(AccessScope.opaque(c), isTrue);
      expect(AccessScope.of(c)!.boldRing, isTrue);
      expect(MediaQuery.boldTextOf(c), isTrue);
      expect(motion(c, 200), Duration.zero);
      if (d.mobile) {
        await t.ensureVisible(find.text('Detail'));
        await t.pumpAndSettle();
        await t.tap(find.text('Detail'));
        await t.pumpAndSettle();
      }
      await t.scrollUntilVisible(
        find.text('Full'),
        360,
        scrollable: find.byType(Scrollable).first,
      );
      await t.pumpAndSettle();
      await t.tap(find.text('Full'));
      await t.pumpAndSettle();
      expect(look.enabled('detail'), isTrue);
      expect(t.takeException(), isNull);
    });
  }
}
