import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/chapter_reading.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/focus/turn_stage.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/tv/pause/flight.dart';
import 'package:wordperch_playground/reader/tv/pause/line.dart';
import 'package:wordperch_playground/reader/tv/pause/view.dart';
import 'package:wordperch_playground/reader/tv/turn.dart';

import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/tv_sofa.dart';

const ok = LogicalKeyboardKey.select;
const left = LogicalKeyboardKey.arrowLeft;
const right = LogicalKeyboardKey.arrowRight;
const down = LogicalKeyboardKey.arrowDown;
const back = LogicalKeyboardKey.escape;

const w = ReaderStrings('en');

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> shareFiles(ReadingSession r) async {
    final files = r.edition.chapters;
    final texts = [
      for (final href in files) await r.editions.chapter(r.edition, href),
    ];
    r
      ..sections = [
        for (final (i, href) in files.indexed)
          {
            'href': href,
            'index': i,
            'title': 'File $i',
            'chapter': i + 1,
            'length': texts[i].length,
            'words': RegExp(r'\S+').allMatches(texts[i]).length,
            'minutes': 4,
          },
      ]
      ..contents = [
        for (final (title, file, half) in [
          ('CHAPTER XXXIV.', 0, false),
          ('CHAPTER XXXV.', 0, true),
          ('Chapter 36: The House', 2, false),
          ('CHAPTER XXXVII.', 2, true),
        ])
          {
            'title': title,
            'href': files[file],
            'offset': half
                ? texts[file].indexOf('\n\n', texts[file].length ~/ 2) + 2
                : 0,
            'depth': 0,
          },
      ];
    r.refresh();
  }

  void sofa(
    String name,
    Future<void> Function(TvSofa sofa) body, {
    Map<String, Object> replies = const {},
  }) => testWidgets(name, (tester) async {
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      final r = sofa.controls.r;
      await shareFiles(r);
      await r.load(0, 0);
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      await body(sofa);
    }, replies: replies);
  });

  void tellPrinted(ReadingSession r) {
    r.chapters.told = [
      for (final one in r.printed!.all)
        {
          'title': one.title,
          'number': one.number,
          'href': r.edition.chapters[one.from.section],
          'offset': one.from.offset,
          'listed': true,
        },
    ];
  }

  PauseLine line(TvSofa sofa) => sofa.tester.widget(find.byType(PauseLine));
  PauseScene scene(TvSofa sofa) => sofa.tester
      .widgetList<CustomPaint>(find.byType(CustomPaint))
      .map((one) => one.painter)
      .whereType<PausePainter>()
      .single
      .scene;
  String sentence(TvSofa sofa) {
    final shown = scene(sofa), at = shown.sentences[shown.index];
    return shown.text.substring(at.start, at.end).trim();
  }

  int seconds(String clock) => [
    for (final part in RegExp(r'\d+').allMatches(clock)) int.parse(part[0]!),
  ].fold(0, (sum, part) => sum * 60 + part);

  Future<void> inChapter35(TvSofa sofa, {required int file}) async {
    final r = sofa.controls.r;
    final from = r.printed!.all[1].from;
    file == 0 ? await r.load(0, from.offset) : await r.load(1, 0);
    await sofa.tour.settle();
  }

  sofa('the line and its times cover a chapter that crosses files', (
    sofa,
  ) async {
    await inChapter35(sofa, file: 0);
    expect((line(sofa).at, line(sofa).gone), (0, '0:00'));
    final whole = seconds(line(sofa).left);
    await sofa.controls.goTo(sofa.controls.r.edition.chapters[1], 0);
    await sofa.tour.settle();
    final gone = seconds(line(sofa).gone), rest = seconds(line(sofa).left);
    expect(gone, greaterThan(0));
    expect(gone + rest, closeTo(whole, 1));
    expect(line(sofa).at, closeTo(gone / whole, .05));
  });

  sofa('stepping crosses the file and only OK moves the place', (sofa) async {
    await inChapter35(sofa, file: 0);
    final tv = sofa.controls, r = tv.r, place = (r.section, r.offset);
    final said = <String>{sentence(sofa)}, times = <int>[];
    while (scene(sofa).text == r.text) {
      times.add(seconds(line(sofa).left));
      await sofa.press(right);
      expect(said.add(sentence(sofa)), isTrue);
    }
    times.add(seconds(line(sofa).left));
    expect(times, [...times]..sort((a, b) => b.compareTo(a)));
    expect((r.section, r.offset), place);
    await sofa.press(left);
    expect(scene(sofa).text, r.text);
    await sofa.press(right, 2);
    final shown = sentence(sofa), left35 = line(sofa).left;
    await sofa.press(back);
    expect((r.section, r.offset, tv.playing), (place.$1, place.$2, false));
    while (sentence(sofa) != shown) {
      await sofa.press(right);
    }
    await sofa.tester.sendKeyEvent(ok);
    await sofa.tester.sendKeyEvent(ok);
    await sofa.tour.settle(2);
    expect((r.section, tv.playing), (1, true));
    expect(r.text.substring(r.offset), startsWith(shown));
    tv.pause();
    await sofa.tour.settle();
    expect(seconds(line(sofa).left), closeTo(seconds(left35), 2));
    await sofa.press(left, 3);
    expect(scene(sofa).text, isNot(r.text));
  });

  sofa('stepping stays inside the printed chapter', (sofa) async {
    await inChapter35(sofa, file: 1);
    final r = sofa.controls.r;
    await sofa.press(right, 90);
    final last = sentence(sofa);
    expect(r.text.trim(), endsWith(last));
    await sofa.press(left, 160);
    expect(line(sofa).gone, '0:00');
    final first = r.printed!.all[1].from;
    expect(scene(sofa).sentences[scene(sofa).index].start, first.offset);
  });

  sofa('no time is shown before it is certain', (sofa) async {
    final r = sofa.controls.r;
    await inChapter35(sofa, file: 0);
    final sure = line(sofa).left;
    expect(sure, isNotEmpty);
    r.sections = [];
    r.refresh();
    await sofa.tour.settle();
    expect((line(sofa).left, line(sofa).gone), ('', ''));
  });

  String? held;
  sofa(
    'a file that has not come leaves the time out, and it never jumps',
    replies: {
      '*': (http.BaseRequest request) =>
          held != null && request.url.queryParameters['href'] == held
          ? http.Response('{}', 503)
          : null,
    },
    (sofa) async {
      final tv = sofa.controls, r = tv.r;
      held = r.edition.chapters[1];
      addTearDown(() => held = null);
      await inChapter35(sofa, file: 0);
      expect((line(sofa).left, line(sofa).gone), ('', '0:00'));
      await sofa.press(right, 60);
      expect(scene(sofa).text, r.text);
      await sofa.press(back);
      await sofa.press(ok);
      held = null;
      await sofa.press(ok);
      await sofa.tour.settle();
      final sure = seconds(line(sofa).left);
      expect(sure, greaterThan(0));
      await sofa.press(right);
      await sofa.press(back);
      expect(seconds(line(sofa).left), sure);
    },
  );

  sofa('from the start goes back to the file the chapter began in', (
    sofa,
  ) async {
    await inChapter35(sofa, file: 1);
    await sofa.press(down, 2);
    await sofa.press(ok);
    await sofa.tour.settle(2);
    final r = sofa.controls.r, from = r.printed!.all[1].from;
    expect(r.section, from.section);
    expect(r.offset, greaterThanOrEqualTo(from.offset));
    expect(sofa.controls.playing, isTrue);
    sofa.controls.pause();
  });

  for (final way in [ReadingWay.focus, ReadingWay.listen]) {
    sofa('${way.name}: Look back opens the chapter that ended inside a file', (
      sofa,
    ) async {
      final voice = Voice(sofa.tester), tv = sofa.controls, r = tv.r;
      tellPrinted(r);
      final to = r.printed!.all[2].to;
      expect(to.section, 2);
      await r.load(2, 0);
      tv.setMode(way);
      await sofa.tour.settle();
      r.seek(r.text.substring(0, to.offset).trimRight().lastIndexOf(' ') + 1);
      tv.play();
      for (var i = 0; i < 60 && !r.turns.active; i++) {
        await sofa.tester.pump(const Duration(milliseconds: 100));
        if (way == ReadingWay.listen) await voice.done();
      }
      await sofa.tester.pump(const Duration(milliseconds: 500));
      expect(r.turns.turn!.label ?? r.turns.turn!.title, 'Chapter 37');
      r.seek(to.offset);
      r.turns.acts!.leave(TurnChoice.review);
      await sofa.tour.settle(20);
      expect(
        sofa.tester.widget<Debrief>(find.byType(Debrief)).chapter.number,
        36,
      );
      r.turns.clear();
      tv.pause();
    });
  }

  for (final way in [ReadingWay.focus, ReadingWay.listen]) {
    sofa('${way.name}: a file that ends inside a chapter shows no card', (
      sofa,
    ) async {
      final voice = Voice(sofa.tester), tv = sofa.controls, r = tv.r;
      tv.setMode(way);
      await sofa.tour.settle();
      Future<void> finish() async {
        r.seek(r.text.trimRight().lastIndexOf(' ') + 1);
        tv.play();
        final at = r.section;
        for (var i = 0; i < 60 && r.section == at && !r.turns.active; i++) {
          await sofa.tester.pump(const Duration(milliseconds: 100));
          if (way == ReadingWay.listen) await voice.done();
        }
        await sofa.tester.pump(const Duration(milliseconds: 500));
      }

      expect(r.chapterGoesOn, isTrue);
      await finish();
      expect((r.section, tv.playing), (1, true));
      expect(find.byType(TvTurn), findsNothing);
      tv.pause();
      await finish();
      expect((r.section, r.turns.active), (1, true));
      final turn = r.turns.turn!;
      expect((turn.label, turn.title), ('Chapter 36', 'The House'));
      expect(turn.canLookBack, isFalse);
      expect(find.text('Chapter 36'), findsOneWidget);
      r.turns.clear();
      tellPrinted(r);
      final past = r.pastHere!;
      expect((past.number, past.at?.$1), (35, r.href));
      tv.pause();
    });
  }

  Future<void> endOf34(TvSofa sofa, Voice voice) async {
    final tv = sofa.controls, r = tv.r;
    final from = r.printed!.all[1].from.offset;
    r.seek(r.text.lastIndexOf('.', from - 4) + 2);
    tv.play();
    for (var i = 0; i < 100 && !r.turns.active; i++) {
      await sofa.tester.pump(const Duration(milliseconds: 100));
      if (tv.way == ReadingWay.listen) await voice.done();
    }
    for (var i = 0; i < 12; i++) {
      await sofa.tester.pump(const Duration(milliseconds: 100));
    }
    expect((r.section, r.turns.active, tv.playing), (0, true, false));
    expect(find.text('Chapter 35'), findsOneWidget);
    expect(find.byType(PauseView), findsNothing);
  }

  for (final way in [ReadingWay.focus, ReadingWay.listen]) {
    sofa('${way.name}: a chapter that ends inside a file has its card', (
      sofa,
    ) async {
      final voice = Voice(sofa.tester), tv = sofa.controls, r = tv.r;
      tv.setMode(way);
      await sofa.tour.settle();
      final from = r.printed!.all[1].from.offset;
      await endOf34(sofa, voice);
      await sofa.press(ok);
      await sofa.tour.settle();
      expect((r.section, r.turns.active, tv.playing), (0, false, true));
      expect(r.offset, greaterThanOrEqualTo(from));
      tv.pause();
      await sofa.tour.settle();
      expect(line(sofa).at, lessThan(.2));

      await endOf34(sofa, voice);
      await sofa.press(back);
      await sofa.tour.settle();
      expect((r.turns.active, tv.playing), (false, false));
    });
  }

  sofa('the sleep timer stops where the printed chapter ends', (sofa) async {
    final voice = Voice(sofa.tester), tv = sofa.controls;
    tv.setMode(ReadingWay.listen);
    await sofa.tour.settle();
    tv.voice!.setTimer(-1);
    await endOf34(sofa, voice);
    expect((tv.voice!.sleep, tv.r.turns.waiting), (0, true));
    tv.r.turns.clear();
  });
}
