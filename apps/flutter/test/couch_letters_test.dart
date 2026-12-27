import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/front/couch/library_find.dart';
import 'package:wordperch_playground/reader/front/covers_once_still.dart';
import 'package:wordperch_playground/ui/couch/big_letter.dart';
import 'package:wordperch_playground/ui/couch/letter_run.dart';

import 'support/couch.dart';
import 'support/front_library.dart';

const _each = 60;

List<String> _names(String letters) => [
  for (final letter in letters.characters)
    for (var i = 0; i < _each; i++) '$letter${'$i'.padLeft(3, '0')}den',
];

Future<void> _list(
  WidgetTester tester,
  Future<void> Function(Couch couch) body, {
  String part = 'Authors',
  List<String>? names,
}) {
  final all = names ?? _names('ABDZ');
  final server = FrontServer(FrontServer.shelf(400), authors: all, series: all);
  return Couch.app(
    tester,
    replies: {
      '*': (http.BaseRequest asked) => server.call(
        http.Request(
          asked.method,
          Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
        ),
      ),
    },
    (couch) async {
      await couch.back();
      await couch.along(Remote.arrowDown, 'Library');
      await couch.press(Remote.select);
      await couch.settle();
      if (part != 'Recently Added') await couch.along(Remote.arrowDown, part);
      await couch.press(Remote.arrowRight);
      await body(couch);
    },
  );
}

Future<void> _held(
  WidgetTester tester,
  Remote key,
  Duration time, {
  Duration busy = Duration.zero,
}) async {
  const step = Duration(milliseconds: 50);
  for (var gone = Duration.zero; gone < time; gone += step) {
    await tester.pump(step);
    sleep(busy);
    await tester.sendKeyRepeatEvent(key, platform: 'android');
  }
  await tester.pump();
}

Future<void> _down(WidgetTester tester, Remote key) =>
    tester.sendKeyDownEvent(key, platform: 'android');
Future<void> _up(WidgetTester tester, Remote key) =>
    tester.sendKeyUpEvent(key, platform: 'android');

String? _letter(WidgetTester tester) =>
    tester.widget<CouchBigLetter>(find.byType(CouchBigLetter)).letter.value;

void main() {
  testWidgets('holding goes by letters after a second and lands on the first', (
    tester,
  ) async {
    await _list(tester, (couch) async {
      expect(couch.focused, startsWith('A000den'));
      await couch.press(Remote.arrowRight, 3);
      await _down(tester, Remote.arrowDown);
      await _held(tester, Remote.arrowDown, const Duration(milliseconds: 900));
      expect(_letter(tester), isNull);
      await _held(tester, Remote.arrowDown, const Duration(milliseconds: 200));
      expect(_letter(tester), 'B');
      expect(couch.lit, hasLength(1));
      await _held(tester, Remote.arrowDown, LetterRun.each);
      expect(_letter(tester), 'D');
      await _up(tester, Remote.arrowDown);
      await tester.pump(const Duration(milliseconds: 400));
      expect(_letter(tester), 'D');
      await tester.pump(const Duration(milliseconds: 150));
      expect(_letter(tester), isNull);
      await couch.settle();
      expect(couch.focused, startsWith('D000den'));
      expect(couch.place.top, greaterThanOrEqualTo(0));
      expect(couch.place.bottom, lessThanOrEqualTo(1080));
      await couch.press(Remote.arrowRight);
      expect(couch.focused, startsWith('D001den'));
    });
  });

  testWidgets('holding stops at the last and at the first letter', (
    tester,
  ) async {
    await _list(tester, (couch) async {
      await _down(tester, Remote.arrowDown);
      await _held(tester, Remote.arrowDown, const Duration(seconds: 4));
      expect(_letter(tester), 'Z');
      await _up(tester, Remote.arrowDown);
      await couch.settle();
      expect(couch.focused, startsWith('Z000den'));
      await couch.press(Remote.arrowDown);
      await _down(tester, Remote.arrowDown);
      await _held(tester, Remote.arrowDown, const Duration(seconds: 2));
      expect(_letter(tester), isNull);
      await _up(tester, Remote.arrowDown);
      expect(couch.focused, startsWith('Z0'));
      await _down(tester, Remote.arrowUp);
      await _held(tester, Remote.arrowUp, const Duration(seconds: 4));
      expect(_letter(tester), 'A');
      await _up(tester, Remote.arrowUp);
      await couch.settle();
      expect(couch.focused, startsWith('A000den'));
      await _down(tester, Remote.arrowUp);
      await _up(tester, Remote.arrowUp);
      await couch.settle();
      expect(couch.focused, 'Find an author');
    });
  });

  testWidgets('a busy machine changes nothing about a hold', (tester) async {
    await _list(tester, (couch) async {
      await _down(tester, Remote.arrowDown);
      await _held(
        tester,
        Remote.arrowDown,
        const Duration(milliseconds: 1100),
        busy: const Duration(milliseconds: 110),
      );
      expect(_letter(tester), 'B');
      await _up(tester, Remote.arrowDown);
      await couch.settle();
      expect(couch.focused, startsWith('B000den'));
    });
  });

  for (final (list, names) in [
    ('rows', [for (var i = 0; i < 900; i++) 'A${'$i'.padLeft(3, '0')}den']),
    ('letters', _names('ABCDEFGHJKLMNOPR')),
  ]) {
    testWidgets('one item stays lit and in sight while $list pass', (
      tester,
    ) async {
      await _list(tester, names: names, (couch) async {
        for (final key in [Remote.arrowDown, Remote.arrowUp]) {
          await _down(tester, key);
          for (var i = 1; i <= 300; i++) {
            await tester.pump(const Duration(milliseconds: 10));
            expect(couch.lit, hasLength(1), reason: '${key.keyLabel} $i');
            if (i % 5 == 0) {
              await tester.sendKeyRepeatEvent(key, platform: 'android');
            }
          }
          await _up(tester, key);
          await couch.settle();
        }
      });
    });
  }

  testWidgets('no letter is passed before the last one was drawn', (
    tester,
  ) async {
    await _list(tester, (couch) async {
      await _down(tester, Remote.arrowDown);
      await _held(tester, Remote.arrowDown, const Duration(milliseconds: 1050));
      expect(_letter(tester), 'B');
      Future<void> frozen() async {
        for (var i = 0; i < 12; i++) {
          await tester.sendKeyRepeatEvent(
            Remote.arrowDown,
            platform: 'android',
          );
          await tester.binding.delayed(const Duration(milliseconds: 50));
        }
      }

      await frozen();
      expect(_letter(tester), 'D');
      await frozen();
      expect(_letter(tester), 'D');
      await _held(
        tester,
        Remote.arrowDown,
        LetterRun.each + const Duration(milliseconds: 50),
      );
      expect(_letter(tester), 'Z');
      await _up(tester, Remote.arrowDown);
    });
  });

  testWidgets('a hold begun on the entry above goes by letters too', (
    tester,
  ) async {
    await _list(tester, (couch) async {
      await couch.press(Remote.arrowUp);
      expect(couch.lit, ['Find an author']);
      await _down(tester, Remote.arrowDown);
      await _held(tester, Remote.arrowDown, const Duration(milliseconds: 1150));
      expect(_letter(tester), 'B');
      await _up(tester, Remote.arrowDown);
      await couch.settle();
      expect(couch.focused, startsWith('B000den'));
      expect(_letter(tester), isNull);
    });
  });

  testWidgets('a held Up stops at the first row', (tester) async {
    await _list(tester, (couch) async {
      await couch.press(Remote.arrowDown);
      await _down(tester, Remote.arrowUp);
      await _held(tester, Remote.arrowUp, const Duration(seconds: 2));
      await _up(tester, Remote.arrowUp);
      expect(couch.focused, startsWith('A000den'));
    });
  });

  testWidgets('accents share their letter and digits come last', (
    tester,
  ) async {
    await _list(
      tester,
      names: ['7th', 'Élan', 'Eden', for (final one in _names('AF')) one],
      (couch) async {
        await couch.press(Remote.channelDown);
        expect(couch.focused, startsWith('Eden'));
        await couch.press(Remote.arrowRight);
        expect(couch.focused, startsWith('Élan'));
        await couch.press(Remote.mediaFastForward);
        expect(couch.focused, startsWith('F000den'));
        await tester.sendKeyEvent(Remote.channelDown, platform: 'android');
        await couch.settle(3);
        expect(_letter(tester), '#');
        expect(couch.focused, startsWith('7th'));
        await couch.press(Remote.channelDown);
        expect(couch.focused, startsWith('7th'));
        await couch.press(Remote.mediaRewind, 2);
        expect(couch.focused, startsWith('Eden'));
        await couch.settle();
        expect(_letter(tester), isNull);
      },
    );
  });

  testWidgets('a list by date only scrolls, without a letter', (tester) async {
    await _list(tester, part: 'Recently Added', (couch) async {
      await _down(tester, Remote.arrowDown);
      await _held(tester, Remote.arrowDown, const Duration(seconds: 2));
      expect(_letter(tester), isNull);
      await _up(tester, Remote.arrowDown);
      await couch.settle();
      expect(couch.focused, startsWith('Tide '));
    });
  });

  for (final (part, label, first) in [
    ('Authors', 'Find an author', 'A000den'),
    ('Series', 'Find a series', 'A000den'),
    ('All Books', 'Search these books', 'Tide '),
  ]) {
    testWidgets('$label opens the keypad and Back returns', (tester) async {
      await _list(tester, part: part, (couch) async {
        expect(couch.focused, startsWith(first));
        await couch.press(Remote.arrowUp);
        expect(couch.lit, [label]);
        await couch.press(Remote.arrowLeft);
        expect(couch.lit, [part]);
        await couch.press(Remote.arrowRight);
        expect(couch.focused, startsWith(first));
        await couch.press(Remote.arrowUp);
        await couch.press(Remote.select);
        await couch.settle();
        expect(find.byType(CouchLibraryFind), findsOneWidget);
        expect(couch.lit, ['a']);
        expect(find.text(label), findsOneWidget);
        await couch.back();
        expect(find.byType(CouchLibrary), findsOneWidget);
        expect(couch.lit, [label]);
        await couch.press(Remote.arrowDown);
        expect(couch.focused, startsWith(first));
      });
    });
  }

  testWidgets('covers wait while letters pass', (tester) async {
    final passing = ValueNotifier(true);
    addTearDown(passing.dispose);
    Widget cover(ValueListenable<bool> held) => Directionality(
      textDirection: TextDirection.ltr,
      child: PassingRow(
        held: held,
        CoversOnceStill(
          ready: false,
          waiting: (_) => const Text('waiting'),
          child: (_) => const Text('cover'),
        ),
      ),
    );
    await tester.pumpWidget(cover(passing));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('waiting'), findsOneWidget);
    passing.value = false;
    await tester.pump(PassingRow.wait);
    await tester.pump();
    expect(find.text('cover'), findsOneWidget);
  });
}
