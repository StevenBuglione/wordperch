import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/narration.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/tv/foot.dart';
import 'package:wordperch_playground/reader/tv/pause/cards.dart';
import 'package:wordperch_playground/reader/tv/pause/flight.dart';
import 'package:wordperch_playground/reader/tv/pause/info.dart';
import 'package:wordperch_playground/reader/tv/pause/letters.dart';
import 'package:wordperch_playground/reader/tv/pause/line.dart';
import 'package:wordperch_playground/reader/tv/pause/view.dart';
import 'package:wordperch_playground/reader/tv/row.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/couch/glass.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/tv_sofa.dart';

const ok = LogicalKeyboardKey.select;
const left = LogicalKeyboardKey.arrowLeft;
const right = LogicalKeyboardKey.arrowRight;
const up = LogicalKeyboardKey.arrowUp;
const down = LogicalKeyboardKey.arrowDown;
const menu = LogicalKeyboardKey.contextMenu;
const back = LogicalKeyboardKey.escape;
const play = LogicalKeyboardKey.mediaPlayPause;

const w = ReaderStrings('en');

void main() {
  setUpAll(PhoneTour.loadFonts);

  void sofa(
    String name,
    Future<void> Function(TvSofa sofa) body, {
    double textScale = 1,
    String? language,
    Map<String, Object> replies = const {},
    bool still = false,
  }) => testWidgets(name, (tester) async {
    if (still) {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(
        tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
      );
    }
    await TvSofa.run(
      tester,
      (sofa) async {
        await sofa.open();
        if (language != null) {
          StyleScope.of(
            tester.element(find.byType(TvRow)),
          )!.change((settings) => settings.setLanguage(language));
        }
        sofa.controls.setMode(ReadingWay.focus);
        await sofa.tour.settle();
        await body(sofa);
      },
      textScale: textScale,
      replies: replies,
      novel: SampleNovel(place: SampleNovel.near(4, 'current,')),
    );
  });

  PauseView view(TvSofa sofa) => sofa.tester.widget(find.byType(PauseView));
  PauseLine line(TvSofa sofa) => sofa.tester.widget(find.byType(PauseLine));
  PausePainter picture(TvSofa sofa) =>
      sofa.tester
              .widgetList<CustomPaint>(find.byType(CustomPaint))
              .map((one) => one.painter)
              .singleWhere((painter) => painter is PausePainter)!
          as PausePainter;
  String sentence(TvSofa sofa) {
    final scene = picture(sofa).scene, at = scene.sentences[scene.index];
    return scene.text.substring(at.start, at.end).trim();
  }

  String? gold(TvSofa sofa) => switch (picture(sofa).scene.word) {
    final word? => picture(sofa).scene.text.substring(word.start, word.end),
    null => null,
  };
  List<String> lit(TvSofa sofa) => <String>{
    for (final element in find.byType(PauseSpot).evaluate())
      if (element.widget case PauseSpot(:final name, lit: true)) name,
    ...Couch(sofa.tester).lit,
  }.toList();

  sofa('a pause opens the sentence the word came from', (sofa) async {
    final tv = sofa.controls;
    expect(gold(sofa), 'current,');
    expect(
      sentence(sofa),
      'Something was moving steadily against the current, in the cool space '
      'under the steps.',
    );
    await sofa.press(ok);
    await sofa.tour.settle();
    expect(tv.playing, isTrue);
    expect(find.byType(PauseView), findsNothing);
    await sofa.press(ok);
    await sofa.tour.settle();
    final word = tv.r.playback.place!;
    expect(view(sofa).open.value, 1);
    expect(
      (picture(sofa).scene.word?.start, picture(sofa).scene.word?.end),
      (word.start, word.end),
    );
  });

  sofa('stepping shows other sentences and keeps the place', (sofa) async {
    final tv = sofa.controls, at = tv.r.offset, before = sentence(sofa);
    final place = line(sofa).at;
    tv.r.changed = false;
    await sofa.press(left, 3);
    expect(sentence(sofa), isNot(before));
    expect(gold(sofa), isNull);
    expect(line(sofa).at, lessThan(place));
    expect(line(sofa).place, place);
    expect(find.text(w.tvPauseReadHere), findsOneWidget);
    expect((tv.r.offset, tv.r.changed), (at, false));
    await sofa.press(back);
    expect(sentence(sofa), before);
    expect(gold(sofa), 'current,');
    expect((tv.r.offset, tv.r.changed, tv.playing), (at, false, false));
  });

  sofa('the line while reading and the line while paused agree', (sofa) async {
    double share() => sofa.tester
        .widgetList<TvLineOfPlace>(find.byType(TvLineOfPlace))
        .single
        .share;
    final paused = sofa.tester.widget<PauseLine>(find.byType(PauseLine)).at;
    await sofa.press(ok);
    expect(share(), closeTo(paused, .02));
  });

  sofa('OK and Play read on from the sentence that is shown', (sofa) async {
    final tv = sofa.controls;
    for (final key in [ok, play]) {
      await sofa.press(left, 2);
      final scene = picture(sofa).scene;
      final start = scene.sentences[scene.index].start;
      await sofa.tester.sendKeyEvent(key);
      await sofa.tester.pump();
      expect((tv.playing, tv.r.offset), (true, start));
      await sofa.tour.settle();
      await sofa.press(key);
    }
  });

  sofa('Play goes on from the same word wherever the light is', (sofa) async {
    final tv = sofa.controls, at = tv.r.offset;
    await sofa.press(down);
    await sofa.press(right);
    await sofa.tester.sendKeyEvent(play);
    await sofa.tester.pump();
    expect((tv.playing, tv.r.offset), (true, at));
    await sofa.tour.settle();
    expect(find.byType(PauseView), findsNothing);
  });

  sofa('no word is missed while the word flies back', (sofa) async {
    final tv = sofa.controls, at = tv.r.playback.position;
    await sofa.tester.sendKeyEvent(ok);
    for (var i = 0; i < 32; i++) {
      await sofa.tester.pump(const Duration(milliseconds: 16));
      expect(tv.r.playback.position, at);
    }
    await sofa.tour.settle();
    expect(tv.r.playback.position, greaterThan(at));
    await sofa.press(ok);
  });

  sofa('holding Right while reading does not open the view', (sofa) async {
    final tv = sofa.controls;
    await sofa.press(ok);
    await sofa.tour.settle();
    await sofa.tester.sendKeyDownEvent(right);
    for (var i = 0; i < 12; i++) {
      await sofa.tester.pump(const Duration(milliseconds: 50));
      await sofa.tester.sendKeyRepeatEvent(right);
      expect(find.byType(PauseView), findsNothing);
    }
    await sofa.tester.sendKeyUpEvent(right);
    await sofa.tester.pump();
    expect(tv.playing, isTrue);
    await sofa.press(ok);
  });

  sofa('one thing is lit and Back closes one layer at a time', (sofa) async {
    expect(lit(sofa), isEmpty);
    expect(line(sofa).lit, isTrue);
    await sofa.press(up);
    expect(lit(sofa), [w.tvPauseListenHere]);
    expect(line(sofa).lit, isFalse);
    await sofa.press(right);
    expect(lit(sofa).single, startsWith(w.settingsSpeed));
    await sofa.press(down, 2);
    expect(lit(sofa), [w.tvPauseInfo]);
    await sofa.press(down);
    expect(lit(sofa), [w.tvPauseFromStart]);
    await sofa.press(up);
    expect(lit(sofa), [w.tvPauseInfo]);
    await sofa.press(down);
    await sofa.press(back);
    expect(lit(sofa), isEmpty);
    expect(line(sofa).lit, isTrue);
    expect(find.text(w.tvPauseInfo).hitTestable(), findsOneWidget);
    await sofa.press(back);
    expect(line(sofa).lit, isFalse);
    expect(find.byType(PauseView), findsOneWidget);
    await sofa.press(back);
    await sofa.tour.settle();
    expect(find.byType(PauseView), findsNothing);
  });

  sofa('the extras rest by themselves and any key brings them', (sofa) async {
    await sofa.press(down);
    await sofa.tester.pump(const Duration(seconds: 9));
    await sofa.tour.settle(4);
    expect(lit(sofa), isEmpty);
    expect(line(sofa).lit, isFalse);
    await sofa.press(down);
    expect(lit(sofa), [w.tvPauseInfo]);
    await sofa.press(up);
    await sofa.press(left);
    final shown = sentence(sofa);
    await sofa.tester.pump(const Duration(seconds: 9));
    await sofa.tour.settle(4);
    expect(sentence(sofa), shown);
    expect(find.text(w.tvPauseGoBack), findsOneWidget);
  });

  sofa('a pause and a start from the phone use the same view', (sofa) async {
    final tv = sofa.controls..play();
    await sofa.tour.settle();
    expect(find.byType(PauseView), findsNothing);
    tv.pause();
    await sofa.tour.settle();
    expect(find.byType(PauseView), findsOneWidget);
    await sofa.press(left);
    final scene = picture(sofa).scene;
    tv.play();
    expect(tv.r.offset, scene.sentences[scene.index].start);
    tv.pause();
  });

  sofa('Chapters lights the one you are in and reads another', (sofa) async {
    final tv = sofa.controls;
    await sofa.press(down);
    await sofa.press(right);
    expect(lit(sofa), [w.libraryBookChapters]);
    await sofa.press(down);
    expect(lit(sofa).single, contains(w.couchChapterNow));
    await sofa.press(left);
    expect(lit(sofa).single, contains(w.couchChapterRead));
    await sofa.press(right, 2);
    expect(lit(sofa).single, startsWith('Jory'));
    await sofa.press(ok);
    await sofa.tour.settle();
    expect((tv.r.section, tv.playing), (5, true));
    await sofa.press(ok);
  });

  sofa('More keeps every control the buttons had', (sofa) async {
    await sofa.press(down);
    await sofa.press(right, 9);
    expect(lit(sofa), [w.readerMore]);
    final names = [
      for (final card in sofa.tester.widgetList<PauseToolCard>(
        find.byType(PauseToolCard),
      ))
        card.name,
    ];
    expect(names, [
      w.tvPauseReadPage,
      w.readerContents,
      w.clientAddBookmark,
      w.readerAsk,
      w.settingsXray,
      w.readerThemesSettings,
      w.tvPauseRest,
    ]);
    await sofa.press(down);
    await sofa.press(ok);
    await sofa.tour.settle();
    expect(sofa.controls.way, ReadingWay.page);
  });

  sofa('Menu still brings the buttons, and only they are lit', (sofa) async {
    await sofa.press(menu);
    expect(sofa.tester.widget<TvRow>(find.byType(TvRow)).shown, isTrue);
    expect(lit(sofa), hasLength(1));
    await sofa.press(back);
    expect(sofa.tester.widget<TvRow>(find.byType(TvRow)).shown, isFalse);
    expect(find.byType(PauseView), findsOneWidget);
  });

  sofa('Speed marks the one in use and changes it', (sofa) async {
    final tv = sofa.controls, before = tv.speed!;
    await sofa.press(up);
    await sofa.press(right);
    await sofa.press(ok);
    expect(lit(sofa).single, w.settingsWordsAMinute(before));
    await sofa.press(down);
    await sofa.press(ok);
    expect(tv.speed, isNot(before));
    expect(find.byType(PauseView), findsOneWidget);
  });

  sofa('Listen pauses into the same view and speaks from a step', (sofa) async {
    final voice = Voice(sofa.tester), tv = sofa.controls;
    await sofa.press(up);
    await sofa.press(ok);
    await sofa.tour.settle();
    expect((tv.way, tv.playing), (ReadingWay.listen, true));
    expect(find.byType(PauseView), findsNothing);
    await sofa.press(ok);
    expect(tv.playing, isFalse);
    expect(find.byType(PauseView), findsOneWidget);
    expect(find.textContaining('−'), findsOneWidget);
    final at = tv.r.offset;
    await sofa.press(left, 2);
    expect(tv.r.offset, at);
    final shown = sentence(sofa);
    await sofa.press(ok);
    expect(tv.playing, isTrue);
    expect(voice.said.last.trim(), shown);
    await sofa.press(down);
    expect(sofa.tester.widget<TvRow>(find.byType(TvRow)).shown, isTrue);
    await sofa.press(back);
    await sofa.press(ok);
  });

  sofa('Reduce motion cuts to the sentence', still: true, (sofa) async {
    await sofa.press(ok);
    await sofa.tester.sendKeyEvent(ok);
    await sofa.tester.pump();
    await sofa.tester.pump();
    expect(view(sofa).open.value, 1);
    expect(picture(sofa).flight, isNull);
  });

  for (final (language, scale) in [('en', 2.0), ('es', 1.0), ('es', 2.0)]) {
    sofa(
      'every panel fits in $language at $scale',
      textScale: scale,
      language: language,
      (sofa) async {
        await sofa.press(up);
        await sofa.press(right);
        await sofa.press(down);
        await sofa.press(left);
        await sofa.press(back);
        await sofa.press(down);
        expect(lit(sofa), [ReaderStrings(language).tvPauseInfo]);
        await sofa.press(right);
        expect(lit(sofa), [ReaderStrings(language).libraryBookChapters]);
        await sofa.press(left);
        for (var i = 0; i < 4; i++) {
          for (final element
              in find
                  .descendant(
                    of: find.byType(PauseView),
                    matching: find.byType(RichText),
                  )
                  .evaluate()) {
            final words = element.renderObject! as RenderParagraph;
            final said = words.text.toPlainText();
            if (element.findAncestorWidgetOfExactType<PauseInfo>() == null) {
              expect(words.didExceedMaxLines, isFalse, reason: said);
            }
            expect(
              words.textSize.height,
              lessThanOrEqualTo(words.size.height + .5),
              reason: said,
            );
          }
          await sofa.press(down);
          await sofa.press(up);
          await sofa.press(right);
        }
        expect(sofa.tester.takeException(), isNull);
      },
    );
  }

  var asked = 0;
  Map<String, Object> people(String state, [List<Object> people = const []]) =>
      {
        '*': (http.BaseRequest request) {
          if (!request.url.path.endsWith('/chapter-people')) return null;
          asked++;
          return http.Response(
            jsonEncode({'state': state, 'people': people}),
            200,
            headers: const {'content-type': 'application/json'},
          );
        },
      };
  Map<String, Object> person(
    String name,
    int start, {
    bool here = true,
    String? href,
  }) => {
    'name': name,
    'quote': 'Mara put a finger on the stripe of stone.',
    'href': href ?? SampleNovel.near(4, 'current,')['href']! as String,
    'start': start,
    'end': start + 40,
    'here': here,
  };

  sofa(
    'a focused card leaves room beside it',
    replies: people('known', [person('Mara', 20), person('Jory', 60)]),
    (sofa) async {
      await sofa.press(down);
      await sofa.press(right);
      await sofa.press(down);
      await sofa.tour.settle();
      Rect pane(int at) => sofa.tester.getRect(
        find
            .descendant(
              of: find.byType(PausePane).at(at),
              matching: find.byType(CouchGlass),
            )
            .first,
      );
      expect(pane(0).width, greaterThan(PausePersonCard.width + 8));
      expect(pane(1).left - pane(0).right, greaterThanOrEqualTo(20));
    },
  );

  sofa(
    'people come from the book and never from further on',
    replies: people('known', [
      person('Mara', 20),
      person('Jory', 90000),
      person('The keeper', 90000, href: 'elsewhere'),
      person('The pilot', 700, here: false),
    ]),
    (sofa) async {
      final at = sofa.controls.r.offset;
      await sofa.press(down);
      await sofa.press(right);
      expect(lit(sofa), [w.tvPauseInChapter]);
      final cards = sofa.tester.widgetList<PausePersonCard>(
        find.byType(PausePersonCard),
      );
      expect(
        [for (final card in cards) (card.person.name, card.person.earlier)],
        [('Mara', null), ('The keeper', null), ('The pilot', w.tvPauseEarlier)],
      );
      final before = sentence(sofa);
      await sofa.press(down);
      await sofa.press(right);
      await sofa.press(ok);
      expect(sentence(sofa), before);
      await sofa.press(right);
      await sofa.press(ok);
      expect(sentence(sofa), before);
      await sofa.press(left, 2);
      await sofa.press(ok);
      expect(sentence(sofa), isNot(before));
      expect(gold(sofa), isNull);
      expect(sofa.controls.r.offset, at);
    },
  );

  setUp(() => asked = 0);

  for (final state in ['nobody', 'unsure']) {
    sofa('no people pill when the names are $state', replies: people(state), (
      sofa,
    ) async {
      await sofa.press(down);
      expect(asked, greaterThan(0));
      expect(find.text(w.tvPauseInfo), findsOneWidget);
      expect(find.text(w.tvPauseInChapter), findsNothing);
    });
  }

  test('a sentence of five lines leaves room for its neighbours', () {
    const long =
        'I am most thankful that the discovery is made in time for me to pay '
        'my respects to him, which I am now going to do, and trust he will '
        'excuse my not having done it before.';
    const text = 'It rained. $long It rained again.';
    final track = NarrationTrack(text);
    final scene = PauseScene(
      text: text,
      sentences: track.sentences,
      index: 1,
      word: null,
      area: PauseView.area,
      scaler: TextScaler.noScaling,
      ink: const Color(0xffffffff),
    );
    expect(track.sentences, hasLength(3));
    expect(scene.neighbours, 2);
    scene.dispose();
  });

  test('a word broken over two lines stays gold in its sentence', () {
    const text = 'One two three-four five.';
    final track = NarrationTrack(text);
    final scene = PauseScene(
      text: text,
      sentences: track.sentences,
      index: 0,
      word: (start: 0, end: text.length),
      area: const Rect.fromLTRB(0, 0, 300, 700),
      scaler: TextScaler.noScaling,
      ink: const Color(0xffffffff),
    );
    expect(scene.height, greaterThan(200));
    scene.dispose();
  });

  testWidgets('the travelling word is pressed once, not set at every size', (
    tester,
  ) async {
    await tester.runAsync(() async {
      TextPainter letter(String said, double size) => TextPainter(
        text: TextSpan(
          text: said,
          style: TextStyle(fontSize: size),
        ),
        textDirection: TextDirection.ltr,
      )..layout();
      final signs = [letter('W', 200), letter('i', 200), letter('g', 80)];
      final sheet = LetterSheet([
        for (final sign in signs) (sign: sign, grain: 1),
      ], 2);
      expect(sheet.image.width, lessThanOrEqualTo(2050));
      final recorder = ui.PictureRecorder();
      sheet.draw(Canvas(recorder), [
        (letter: 0, at: const Offset(300, 300), scale: .5, strength: 1),
      ]);
      final picture = recorder.endRecording();
      final image = await picture.toImage(600, 600);
      final bytes = (await image.toByteData())!;
      Rect? ink;
      for (var y = 0; y < 600; y++) {
        for (var x = 0; x < 600; x++) {
          if (bytes.getUint8((y * 600 + x) * 4 + 3) < 128) continue;
          final dot = Rect.fromLTWH(x.toDouble(), y.toDouble(), 1, 1);
          ink = ink?.expandToInclude(dot) ?? dot;
        }
      }
      expect(ink!.center.dx, closeTo(300, 2));
      expect(ink.width, closeTo(signs.first.width / 2, 3));
      expect(ink.bottom, closeTo(300, 27));
      picture.dispose();
      image.dispose();
      sheet.dispose();
      for (final sign in signs) {
        sign.dispose();
      }
    });
  });
}
