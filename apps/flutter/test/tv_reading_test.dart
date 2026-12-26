import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/book_turner.dart';
import 'package:wordperch_playground/reader/chapter_scroll.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listen_tv.dart';
import 'package:wordperch_playground/reader/page_text.dart';
import 'package:wordperch_playground/reader/tv/contents.dart';
import 'package:wordperch_playground/reader/tv/foot.dart';
import 'package:wordperch_playground/reader/tv/pages.dart';
import 'package:wordperch_playground/reader/tv/row.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/tv_sofa.dart';
import 'support/unnamed_part.dart';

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
    Map<String, String> settings = const {},
  }) => testWidgets(
    name,
    (tester) => TvSofa.run(
      tester,
      (sofa) async {
        await sofa.open();
        await body(sofa);
      },
      textScale: textScale,
      settings: settings,
    ),
  );

  TvRow row(TvSofa sofa) => sofa.tester.widget(find.byType(TvRow));

  List<String> lit(TvSofa sofa) => Couch(sofa.tester).lit;

  String focused(TvSofa sofa) => lit(sofa).single;

  sofa('a page is whole: it never scrolls and no line is cut', (sofa) async {
    expect(find.byType(ChapterScroll), findsNothing);
    expect(find.byType(BookTurner), findsOneWidget);
    final pages = find.byType(PageText);
    expect(pages, findsWidgets);
    for (final page in pages.evaluate()) {
      final box = page.renderObject! as RenderBox;
      final at = box.localToGlobal(Offset.zero) & box.size;
      if (at.left < 0 || at.left > tvScreen.width) continue;
      expect(at.top, greaterThanOrEqualTo(142));
      expect(at.bottom, lessThanOrEqualTo(tvScreen.height - TvPages.foot + 1));
      expect(at.left, greaterThanOrEqualTo(96));
      expect(at.right, lessThanOrEqualTo(tvScreen.width - 96 + 1));
    }
  });

  sofa('a part without a name shows no pages or time left', (sofa) async {
    final r = sofa.controls.r;
    final pages = find.textContaining(RegExp(r'pages? left|Last page'));
    String? foot() =>
        sofa.tester.widgetList<TvFoot>(find.byType(TvFoot)).firstOrNull?.left;
    final named = (contents: r.contents, sections: r.sections);
    for (final way in ReadingWay.values) {
      final page = way == ReadingWay.page;
      sofa.controls.setMode(way);
      await sofa.tour.settle(30);
      page
          ? expect(pages, findsOneWidget)
          : expect(foot(), isNotEmpty, reason: way.name);
      unnamePart(r);
      await sofa.tour.settle(6);
      page
          ? expect(pages, findsNothing)
          : expect(foot(), isEmpty, reason: way.name);
      r
        ..contents = named.contents
        ..sections = named.sections
        ..refresh();
    }
  });

  sofa('two pages lie side by side and Right turns both', (sofa) async {
    final r = sofa.controls.r;
    final first = r.visiblePage!;
    await sofa.press(right);
    await sofa.tour.settle(40);
    expect(r.offset, first.end);
    await sofa.press(left);
    await sofa.tour.settle(40);
    expect(r.offset, 0);
    expect(row(sofa).shown, isFalse);
  });

  sofa('large text gets one page to itself', textScale: 1.6, (sofa) async {
    expect(sofa.tester.widget<BookTurner>(find.byType(BookTurner)).columns, 1);
  });

  sofa('holding Right turns steadily and stops with the key', (sofa) async {
    final r = sofa.controls.r;
    await sofa.hold(right, 40);
    await sofa.tour.settle(60);
    final at = (r.section, r.offset);
    expect(at.$1 * 100000 + at.$2, greaterThan(0));
    await sofa.tour.settle(60);
    expect((r.section, r.offset), at);
  });

  sofa('OK, Down and Menu bring the controls and Back hides them', (
    sofa,
  ) async {
    for (final key in [ok, down, menu]) {
      await sofa.press(key);
      expect(row(sofa).shown, isTrue);
      expect(focused(sofa), w.settingsPage);
      await sofa.press(back);
      expect(row(sofa).shown, isFalse);
      expect(find.byType(BookTurner), findsOneWidget);
    }
  });

  sofa('the controls keep one item focused and hide by themselves', (
    sofa,
  ) async {
    await sofa.press(ok);
    final seen = [focused(sofa)];
    for (var i = 0; i < 6; i++) {
      await sofa.press(right);
      seen.add(focused(sofa));
    }
    expect(seen.first, w.settingsPage);
    expect(seen[1], w.readerContents);
    expect(seen[2], w.clientAddBookmark);
    expect(seen.last, w.readerMore);
    await sofa.tester.pump(const Duration(seconds: 7));
    await sofa.tour.settle();
    expect(row(sofa).shown, isFalse);
  });

  sofa('Focus plays and pauses with OK and shows no buttons', (sofa) async {
    final tv = sofa.controls..setMode(ReadingWay.focus);
    await sofa.tour.settle();
    await sofa.press(ok);
    expect(tv.playing, isTrue);
    expect(row(sofa).shown, isFalse);
    final speed = tv.speed!;
    await sofa.press(up);
    expect(tv.speed, greaterThan(speed));
    await sofa.press(down);
    expect(tv.speed, speed);
    await sofa.press(ok);
    expect(tv.playing, isFalse);
    final at = tv.r.offset;
    await sofa.press(right);
    expect(tv.r.offset, at);
    await sofa.press(play);
    expect(tv.playing, isTrue);
    expect(tv.r.offset, greaterThan(at));
    await sofa.press(play);
    expect(tv.playing, isFalse);
  });

  sofa('Contents opens on your chapter, by name, and goes there', (sofa) async {
    await sofa.press(ok);
    await sofa.press(right);
    await sofa.press(ok);
    expect(find.byType(TvContents), findsOneWidget);
    expect(focused(sofa), startsWith('The Crossing'));
    await sofa.press(down);
    expect(focused(sofa), startsWith('The House on the Far Bank'));
    await sofa.press(ok);
    await sofa.tour.settle();
    expect(find.byType(TvContents), findsNothing);
    expect(sofa.controls.r.section, 1);
    expect(row(sofa).shown, isFalse);
    await sofa.press(right);
    await sofa.tour.settle(40);
    expect(sofa.controls.r.offset, greaterThan(0));
  });

  sofa('a long press that closed a panel does nothing to the page', (
    sofa,
  ) async {
    await sofa.press(ok);
    await sofa.press(right);
    await sofa.press(ok);
    await sofa.press(down);
    await sofa.hold(ok, 14);
    expect(focused(sofa), w.readerHoldRead);
    expect(sofa.controls.r.section, 0);
    await sofa.tester.sendKeyDownEvent(ok, platform: 'android');
    await sofa.tour.settle();
    for (var i = 0; i < 6; i++) {
      await sofa.tester.sendKeyRepeatEvent(ok, platform: 'android');
      await sofa.tester.pump(const Duration(milliseconds: 50));
    }
    await sofa.tester.sendKeyUpEvent(ok, platform: 'android');
    await sofa.tour.settle();
    expect(find.byType(TvContents), findsNothing);
    expect(sofa.controls.r.section, 1);
    expect(sofa.controls.r.offset, 0);
    expect(row(sofa).shown, isFalse);
  });

  sofa('a held chapter can be listened to from its beginning', (sofa) async {
    await sofa.press(ok);
    await sofa.press(right);
    await sofa.press(ok);
    await sofa.press(down);
    await sofa.hold(ok, 14);
    await sofa.press(down);
    expect(focused(sofa), w.readerHoldListen);
    expect(find.text(w.readerChapterLookBack), findsNothing);
    await sofa.press(ok);
    await sofa.tour.settle();
    expect(find.byType(TvContents), findsNothing);
    expect(sofa.controls.r.section, 1);
    expect(sofa.controls.way, ReadingWay.listen);
  });

  sofa('Back from a held chapter keeps the Contents open', (sofa) async {
    await sofa.press(ok);
    await sofa.press(right);
    await sofa.press(ok);
    await sofa.press(down);
    await sofa.hold(ok, 14);
    await sofa.press(back);
    await sofa.tour.settle();
    expect(find.byType(TvContents), findsOneWidget);
    expect(focused(sofa), startsWith('The House on the Far Bank'));
    expect(sofa.controls.r.section, 0);
  });

  sofa('Back from Contents returns to the page', (sofa) async {
    await sofa.press(ok);
    await sofa.press(right);
    await sofa.press(ok);
    await sofa.press(right);
    await sofa.press(back);
    await sofa.tour.settle();
    expect(find.byType(TvContents), findsNothing);
    expect(find.byType(BookTurner), findsOneWidget);
    expect(sofa.controls.r.section, 0);
  });

  sofa('Play starts listening from the page and pauses it', (sofa) async {
    await sofa.press(play);
    await sofa.tour.settle();
    final tv = sofa.controls;
    expect(tv.way, ReadingWay.listen);
    await sofa.press(LogicalKeyboardKey.mediaFastForward);
    expect(tv.r.offset, greaterThan(0));
  });

  sofa('the text size changes under the open page', (sofa) async {
    final tv = sofa.controls;
    final size = tv.now.textSize;
    await sofa.press(ok);
    await sofa.press(right, 5);
    await sofa.press(ok);
    await sofa.press(right);
    expect(tv.now.textSize, greaterThan(size));
    await sofa.press(left, 2);
    expect(tv.now.textSize, lessThan(size));
  });

  sofa('a round control says its name above it and moves nothing', (
    sofa,
  ) async {
    Rect at(int index) => sofa.tester.getRect(
      find.descendant(
        of: find.byType(TvRow),
        matching: find.byKey(ValueKey(index)),
      ),
    );
    await sofa.press(ok);
    final before = [for (var i = 0; i < 8; i++) at(i)];
    await sofa.press(right);
    expect(focused(sofa), w.readerContents);
    final name = find.descendant(
      of: find.byType(TvRow),
      matching: find.text(w.readerContents),
    );
    expect(name, findsOneWidget);
    final place = sofa.tester.getRect(name);
    expect(place.bottom, lessThanOrEqualTo(at(3).top));
    expect(place.top, greaterThanOrEqualTo(tvScreen.height - TvPages.foot));
    expect(place.center.dx, closeTo(at(3).center.dx, 1));
    expect([for (var i = 0; i < 8; i++) at(i)], before);
  });

  sofa('Listen has the voice and the sleep timer under More', (sofa) async {
    await sofa.press(play);
    await sofa.tour.settle();
    await sofa.press(down);
    await sofa.press(right, 9);
    expect(focused(sofa), w.readerMore);
    await sofa.press(ok);
    expect(find.text(w.readerListenVoice), findsOneWidget);
    expect(find.text(w.readerListenSleepTimer), findsOneWidget);
    expect(find.text(w.tvReaderSpeakNote), findsNothing);
  });

  sofa('holding OK goes on in Listen at the same word, and back', (sofa) async {
    final tv = sofa.controls..setMode(ReadingWay.focus);
    await tv.goTo(tv.r.href, 300);
    await sofa.tour.settle();
    await sofa.press(ok);
    expect(tv.playing, isTrue);

    Future<int> holdOk() async {
      await sofa.tester.sendKeyDownEvent(ok);
      final at = tv.r.offset;
      expect(tv.playing, isFalse);
      await sofa.tester.pump(const Duration(milliseconds: 520));
      await sofa.tester.sendKeyUpEvent(ok);
      return at;
    }

    final word = await holdOk();
    expect(tv.way, ReadingWay.listen);
    expect(tv.voice!.track.word(tv.r.offset), tv.voice!.track.word(word));
    await sofa.tour.settle(2);
    expect(tv.playing, isTrue);
    final spoken = await holdOk();
    expect(tv.way, ReadingWay.focus);
    expect(tv.r.playback.position, spoken);
    expect(tv.playing, isTrue);
    await sofa.press(ok);
  });

  sofa('a held OK while paused changes the mode and stays paused', (
    sofa,
  ) async {
    final tv = sofa.controls..setMode(ReadingWay.focus);
    await sofa.tour.settle();
    await sofa.tester.sendKeyDownEvent(ok);
    await sofa.tester.pump(const Duration(milliseconds: 520));
    await sofa.tester.sendKeyUpEvent(ok);
    await sofa.tour.settle();
    expect(tv.way, ReadingWay.listen);
    expect(tv.playing, isFalse);
  });

  sofa('the controls open on the other of Listen and Focus', (sofa) async {
    final tv = sofa.controls..setMode(ReadingWay.focus);
    await sofa.tour.settle();
    await sofa.press(ok);
    final tests = Couch(sofa.tester);
    await tests.walk(
      'Focus to Listen',
      [menu, ok],
      most: 2,
      sees: find.byType(TvListen),
    );
    expect(tv.playing, isTrue);
    await tests.walk('Listen to Focus', [down, ok], most: 2);
    expect(tv.way, ReadingWay.focus);
    expect(tv.playing, isTrue);
    await sofa.press(ok);
  });

  sofa('the remote plays and pauses the small player on Home', (sofa) async {
    await sofa.press(play);
    await sofa.tour.settle();
    final player = sofa.controls.voice!;
    expect(player.canPause, isTrue);
    await sofa.press(back);
    if (find.byType(TvListen).evaluate().isNotEmpty) await sofa.press(back);
    expect(find.byType(TvListen), findsNothing);
    expect(sofa.controls.voice, player);
    await sofa.press(play);
    expect(player.canPause, isFalse);
    await sofa.press(play);
    expect(player.canPause, isTrue);
    await sofa.press(play);
  });

  sofa('Listen ends as many minutes from now as it says are left', (
    sofa,
  ) async {
    sofa.controls.setMode(ReadingWay.listen);
    await sofa.tour.settle();
    if (!sofa.controls.playing) await sofa.press(ok);
    final foot = sofa.tester.widget<TvFoot>(find.byType(TvFoot));
    final minutes = int.parse(RegExp(r'\d+').firstMatch(foot.left)!.group(0)!);
    final context = sofa.tester.element(find.byType(TvListen));
    String at(DateTime now) =>
        MaterialLocalizations.of(context).formatTimeOfDay(
          TimeOfDay.fromDateTime(now.add(Duration(minutes: minutes))),
        );
    final now = DateTime.now();
    expect(
      [
        at(now),
        at(now.subtract(const Duration(minutes: 1))),
      ].map((time) => 'Ends at $time'),
      contains(foot.right),
    );
    await sofa.press(ok);
  });

  testWidgets('the controls are drawn before they are first asked for', (
    tester,
  ) async {
    double seen() =>
        tester.widget<AnimatedOpacity>(find.byType(AnimatedOpacity)).opacity;
    await tester.pumpWidget(
      MaterialApp(
        home: TvRow(
          [
            [
              (
                name: 'Focus',
                icon: Icons.mic_none,
                symbol: null,
                chosen: false,
                spelled: true,
                run: () {},
              ),
            ],
          ],
          at: 0,
          shown: false,
          ink: const Color(0xffffffff),
          point: (_) {},
        ),
      ),
    );
    expect(seen(), inExclusiveRange(1 / 255, .01));
    await tester.pump(const Duration(seconds: 1));
    expect(seen(), 0);
  });
}
