import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/chapter_reading.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/speaker.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

class _Quiet implements Speaker {
  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

class _Aloud implements Speaker {
  final phrases = <String>[];

  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary word, {
    bool deviceOnly = false,
  }) async {
    phrases.add(text);
    word(0, text.length);
    await Future<void>.delayed(const Duration(milliseconds: 1));
    return true;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, ReadingSession r) body,
) => PhoneTour.run(
  tester,
  (tour) async {
    await tour.show(ReadingPage(tour.session, tour.book, null));
    await tour.settle(40);
    final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
    r.sections = [
      for (final href in r.edition.chapters)
        {
          'href': href,
          'length': r.edition.lengthOf(href),
          'words': RegExp(
            r'\S+',
          ).allMatches(await r.editions.chapter(r.edition, href)).length,
          'minutes': 4,
        },
    ];
    await body(tour, r);
  },
  screen: const Size(402, 874),
  novel: SampleNovel(),
  settings: {'reader.turn': 'slide', 'reader.layout': 'pages'},
);

Future<int> _paragraphNearMiddle(ReadingSession r, String href) async {
  final text = await r.editions.chapter(r.edition, href);
  return text.indexOf('\n', text.length ~/ 2) + 1;
}

Future<void> _shareFiles(ReadingSession r) async {
  final [first, second, ...] = r.edition.chapters;
  r.contents = [
    {'title': 'Chapter 1', 'href': first, 'offset': 0, 'depth': 0},
    {
      'title': 'Chapter 2',
      'href': first,
      'offset': await _paragraphNearMiddle(r, first),
      'depth': 0,
    },
    {
      'title': 'Chapter 3',
      'href': second,
      'offset': await _paragraphNearMiddle(r, second),
      'depth': 0,
    },
  ];
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A chapter that is a whole file runs as long as its file', (
    tester,
  ) async {
    await _open(tester, (tour, r) async {
      r.contents = [
        for (final (i, href) in r.edition.chapters.indexed)
          {'title': 'Chapter ${i + 1}', 'href': href, 'offset': 0, 'depth': 0},
      ];
      expect(r.printed, isNotNull);
      final player = ListenController(r, engine: _Quiet());
      final words = player.track.words.length;
      expect(player.span.total, words);
      player.seek(.5);
      await tour.settle(10);
      expect((r.section, r.offset), (0, player.track.target(.5)));
      expect(player.position, player.track.fraction(r.offset));
      expect(
        player.chapterMinutes,
        (words - player.track.word(r.offset)) /
            (ListenController.wordsAMinute * player.rate),
      );
      expect(r.chapterShare, r.fraction);
      expect(r.focusLeft(), r.playback.timeLeft());
      final pages = r.numbered, numbers = pages.numbers!;
      expect(
        pages.leftInChapter,
        numbers.numberOf(numbers.lastBefore(1)) - pages.number!,
      );
      player.dispose();
    });
  });

  testWidgets('Listen runs over the chapter and reaches the next file', (
    tester,
  ) async {
    await _open(tester, (tour, r) async {
      await _shareFiles(r);
      final player = ListenController(r, engine: _Quiet());
      r.seek(r.printed!.all[1].from.offset);
      expect(player.position, 0);
      final whole = player.chapterMinutes;
      expect(player.minutesLeft, whole.round());
      player.seek(.9);
      await tour.settle(20);
      expect(r.section, 1);
      expect(r.printed!.at(r.section, r.offset)?.number, 2);
      expect(player.position, closeTo(.9, .01));
      expect(player.chapterMinutes, closeTo(whole * .1, whole * .01));
      player.seek(0);
      await tour.settle(20);
      expect(r.section, 0);
      expect(player.position, closeTo(0, .01));
      player.dispose();
    });
  });

  Future<_Aloud> hear(
    PhoneTour tour,
    ReadingSession r, {
    bool Function({required bool stops})? atEnd,
  }) async {
    final voice = _Aloud();
    final player = ListenController(r, engine: voice)..atEnd = atEnd;
    player.setTimer(-1);
    player.toggle();
    for (var i = 0; i < 400 && player.canPause; i++) {
      await tour.tester.pump(const Duration(milliseconds: 20));
    }
    expect(player.playing, isFalse);
    expect(player.sleep, 0);
    player.dispose();
    return voice;
  }

  testWidgets('The timer stops at the next heading inside a file', (
    tester,
  ) async {
    await _open(tester, (tour, r) async {
      await _shareFiles(r);
      final end = r.printed!.all[0].to;
      final voice = await hear(tour, r);
      expect(r.section, 0);
      expect(r.offset, lessThanOrEqualTo(end.offset));
      expect(r.text.substring(r.offset, end.offset).trim(), isEmpty);
      expect(voice.phrases, isNotEmpty);
    });
  });

  testWidgets('The timer carries the chapter into the next file', (
    tester,
  ) async {
    await _open(tester, (tour, r) async {
      await _shareFiles(r);
      final second = r.printed!.all[1];
      r.seek(second.from.offset);
      var cards = 0;
      await hear(
        tour,
        r,
        atEnd: ({required stops}) {
          cards++;
          return true;
        },
      );
      expect(cards, 1);
      expect(r.section, 1);
      expect(r.printed!.at(r.section, r.offset)?.number, 2);
      expect(r.text.substring(r.offset, second.to.offset).trim(), isEmpty);
    });
  });

  testWidgets('Focus reads on where the chapter goes on in the next file', (
    tester,
  ) async {
    await _open(tester, (tour, r) async {
      await _shareFiles(r);
      expect(r.chapterGoesOn, isTrue);
      r.mode(true);
      await tour.settle(20);
      r.seek(r.text.length - 20);
      r.start();
      for (var i = 0; i < 200 && r.section == 0; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
      expect(r.section, 1);
      expect(r.turns.active, isFalse);
      r.pause();
      r.contents = [];
      expect(r.chapterGoesOn, isFalse);
    });
  });

  testWidgets('In a book of files the timer stops with the file', (
    tester,
  ) async {
    await _open(tester, (tour, r) async {
      r.contents = [];
      await hear(tour, r);
      expect((r.section, r.offset), (0, r.text.length));
    });
  });

  testWidgets('The slider and the share cross files both ways', (tester) async {
    await _open(tester, (tour, r) async {
      await _shareFiles(r);
      r.seek(r.printed!.all[1].from.offset);
      expect(r.chapterShare, 0);
      await r.goToShare(.8);
      await tour.settle(20);
      expect(r.section, 1);
      expect(r.chapterShare, closeTo(.8, .01));
      await r.goToShare(.1);
      await tour.settle(20);
      expect(r.section, 0);
      expect(r.chapterShare, closeTo(.1, .01));
    });
  });

  testWidgets('Pages left reach zero on the page before the next chapter', (
    tester,
  ) async {
    await _open(tester, (tour, r) async {
      await _shareFiles(r);
      final pages = r.numbered, third = r.printed!.all[2].from;
      r.seek(r.printed!.all[1].from.offset);
      await tour.settle(20);
      final left = pages.leftInChapter!, here = pages.number!;
      expect(pages.chapterCounted, isTrue);
      await pages.open(here + left);
      await tour.settle(20);
      expect(pages.leftInChapter, 0);
      expect(r.section, 1);
      await pages.open(here + left + 1);
      await tour.settle(20);
      expect(r.offset, greaterThan(0));
      expect(
        pages.pageOf(third.section, third.offset),
        lessThanOrEqualTo(here + left + 1),
      );
    });
  });
}
