import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/late_letters.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/letters_shown.dart';
import 'package:wordperch_playground/reader/page_layout.dart';
import 'package:wordperch_playground/ui/typography.dart';

Future<void> _load(String family, List<String> assets) {
  final loader = FontLoader(family);
  for (final asset in assets) {
    loader.addFont(rootBundle.load('assets/$asset.ttf'));
  }
  return loader.load();
}

class _Shelf extends CachingAssetBundle {
  _Shelf({this.named = const []});
  final List<String> named;
  final asked = <String>[];
  final waits = <String, Completer<ByteData>>{};
  bool offline = false;
  @override
  Future<ByteData> load(String key) {
    if (key == 'FontManifest.json') {
      final list = [
        {
          'family': 'Any',
          'fonts': [
            for (final name in named) {'asset': name},
          ],
        },
      ];
      return Future.value(ByteData.sublistView(utf8.encode(jsonEncode(list))));
    }
    asked.add(key);
    if (offline) return Future.error(StateError('offline'));
    return waits[key]?.future ?? Future.value(ByteData(1));
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const words = 'The kettle had gone cold before she thought of it again. ';

  setUpAll(() async {
    await _load('Slanted', ['newsreader']);
    await _load('Newsreader', ['newsreader', 'newsreader-italic']);
    await _load('Inter', ['inter', 'inter-italic']);
    await _load(codeFamily, ['jetbrains-mono']);
  });

  List<LineMetrics> lines(TextSpan span) {
    final painter = TextPainter(text: span, textDirection: TextDirection.ltr)
      ..layout(maxWidth: 340);
    addTearDown(painter.dispose);
    return painter.computeLineMetrics();
  }

  TextSpan mixed(TextStyle body, TextStyle word) => TextSpan(
    style: body,
    children: [
      const TextSpan(text: words),
      TextSpan(text: 'again', style: word),
      const TextSpan(text: ' $words$words'),
    ],
  );

  for (final (name, style) in [
    ('a book page', type(21, book: true, height: 33 / 21, optical: true)),
    ('an answer', type(17, height: 1.5)),
    ('a quote', type(19, book: true, height: 1.42)),
    ('a table', type(16, height: 1.36)),
  ]) {
    test('an italic or code word keeps the lines of $name where they were', () {
      final plain = lines(mixed(style, style));
      for (final word in [
        style.copyWith(fontStyle: FontStyle.italic),
        if (name != 'a book page' && name != 'a quote') codeType(style),
      ]) {
        for (final (i, line) in lines(mixed(style, word)).indexed) {
          if (i >= plain.length) break;
          expect(line.height, closeTo(plain[i].height, .01));
          expect(line.baseline, closeTo(plain[i].baseline, .01));
        }
      }
    });
  }

  test('a page measured before the italics joined is measured again', () async {
    final late = LateLetters(
      bundle: _Shelf(),
      moving: () => false,
      showing: () => false,
      add: (_, _) async {},
    );
    final page = PageLayout(
      words,
      type(21, book: true),
      TextScaler.noScaling,
      const Size(340, 620),
    );
    expect(page.stale, isFalse);
    await late.before('Newsreader');
    expect(page.stale, isTrue);
    expect(page.like(words, null).stale, isFalse);
  });

  test('a saved place stays on its page when the italics arrive', () {
    final source = List.filled(160, words).join();
    final marks = [
      for (var at = 0; at + 40 < source.length; at += 90)
        {'kind': 'em', 'start': at, 'end': at + 60},
    ];
    PageLayout layout(String family) => PageLayout(
      source,
      type(21, book: true, height: 33 / 21).copyWith(fontFamily: family),
      TextScaler.noScaling,
      const Size(340, 620),
      markup: ChapterStyle(source, marks),
    );
    final before = layout('Slanted'), after = layout('Newsreader');
    final starts = <int>[];
    var moved = 0;
    for (var at = 0; at < source.length;) {
      final old = before.page(at), now = after.page(at);
      expect(now.start, lessThanOrEqualTo(at));
      expect(now.end, greaterThan(at));
      if (old.start != now.start) moved++;
      starts.add(old.start);
      at = old.end;
    }
    expect(starts.length, greaterThan(5));
    expect(moved, greaterThan(0));
  });

  group('letters that arrive after the opening', () {
    const slanted = 'assets/newsreader-italic.ttf';
    const brief = Duration(milliseconds: 60);
    late List<String> added;
    late bool moving, showing;
    LateLetters letters(_Shelf shelf) => LateLetters(
      bundle: shelf,
      moving: () => moving,
      showing: () => showing,
      add: (family, bytes) async => added.add(family),
      pause: const Duration(milliseconds: 5),
    );
    setUp(() {
      added = [];
      moving = showing = false;
    });

    test('a device that starts with them fetches nothing', () async {
      final shelf = _Shelf(named: [for (final face in lateFaces) face.asset]);
      final late = letters(shelf);
      await late.bring();
      expect(await late.before('Newsreader', within: brief), isTrue);
      expect(shelf.asked, isEmpty);
      expect(added, isEmpty);
    });

    test('they join once nothing moves and no slanted text shows', () async {
      showing = true;
      final late = letters(_Shelf());
      final done = late.bring();
      await Future<void>.delayed(const Duration(milliseconds: 30));
      expect(added, isEmpty);
      showing = false;
      final release = late.keep();
      await Future<void>.delayed(const Duration(milliseconds: 80));
      expect(added, isEmpty);
      release();
      release();
      await done;
      expect(added, ['Newsreader', 'Inter', codeFamily]);
    });

    test('a chapter with italics takes only the ones it needs', () async {
      final shelf = _Shelf();
      final late = letters(shelf);
      expect(await late.before('Newsreader', within: brief), isTrue);
      expect(shelf.asked, [slanted]);
      expect(added, ['Newsreader']);
      await late.bring();
      expect(added, ['Newsreader', 'Inter', codeFamily]);
    });

    test('a slow connection never holds a chapter back for long', () async {
      final shelf = _Shelf()..waits[slanted] = Completer<ByteData>();
      final late = letters(shelf);
      expect(await late.before('Newsreader', within: brief), isFalse);
      expect(added, isEmpty);
      shelf.waits[slanted]!.complete(ByteData(1));
      expect(await late.before('Newsreader', within: brief), isTrue);
    });

    test('a page that is still turning keeps its letters', () async {
      moving = true;
      final late = letters(_Shelf());
      expect(await late.before('Newsreader', within: brief), isFalse);
      expect(added, isEmpty);
    });

    test('a failed download is asked for again', () async {
      final shelf = _Shelf()..offline = true;
      final late = letters(shelf);
      expect(await late.before('Newsreader', within: brief), isFalse);
      shelf.offline = false;
      expect(await late.before('Newsreader', within: brief), isTrue);
      expect(shelf.asked, [slanted, slanted]);
    });
  });

  testWidgets('only slanted or code words on screen count', (tester) async {
    Future<void> show(TextStyle? word, {bool hidden = false}) =>
        tester.pumpWidget(
          MaterialApp(
            home: Offstage(
              offstage: hidden,
              child: Text.rich(
                TextSpan(
                  text: words,
                  children: [TextSpan(text: 'again', style: word)],
                ),
              ),
            ),
          ),
        );
    await show(null);
    expect(showsLateLetters(), isFalse);
    await show(const TextStyle(fontStyle: FontStyle.italic));
    expect(showsLateLetters(), isTrue);
    await show(const TextStyle(fontStyle: FontStyle.italic), hidden: true);
    expect(showsLateLetters(), isFalse);
    await show(codeType(const TextStyle(fontSize: 17, height: 1.5)));
    expect(showsLateLetters(), isTrue);
  });
}
