import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/tv_controls.dart';

import 'support/phone_tour.dart';
import 'support/tv_sofa.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  void sofa(String name, Future<void> Function(TvSofa sofa) body) =>
      testWidgets(
        name,
        (tester) => TvSofa.run(tester, (sofa) async {
          await sofa.open();
          await body(sofa);
        }),
      );

  sofa('what is on the TV names the book, the chapter and the place', (
    sofa,
  ) async {
    final now = sofa.controls.now;
    expect(now.book, 'test');
    expect(now.chapter, contains('The Crossing'));
    expect(now.way, ReadingWay.page);
    expect(now.playing, isFalse);
    expect(now.able.turnPages, isTrue);
    expect(now.able.play, isFalse);
  });

  sofa('a mode, a sentence and a speed work in Focus', (sofa) async {
    final tv = sofa.controls..setMode(ReadingWay.focus);
    await sofa.tour.settle();
    expect(tv.now.way, ReadingWay.focus);
    expect(tv.now.able.turnPages, isFalse);
    final speed = tv.speed!, at = tv.now.offset;
    tv.faster();
    expect(tv.speed, speed + TvControls.quicken);
    tv
      ..slower()
      ..forward();
    expect(tv.speed, speed);
    expect(tv.now.offset, greaterThan(at));
    tv.back();
    expect(tv.now.offset, at);
    tv.play();
    expect(tv.playing, isTrue);
    tv.play();
    expect(tv.playing, isTrue);
    tv.pause();
    expect(tv.playing, isFalse);
  });

  sofa('listening goes back and forward fifteen seconds', (sofa) async {
    final tv = sofa.controls..setMode(ReadingWay.listen);
    await sofa.tour.settle();
    expect(tv.now.able.step, isTrue);
    tv.forward();
    final words = tv.voice!.track.word(tv.r.offset);
    expect(words, inInclusiveRange(42, 43));
    tv.back();
    expect(tv.now.offset, 0);
  });

  sofa('it goes to a chapter by name and refuses a place not in the book', (
    sofa,
  ) async {
    final tv = sofa.controls;
    await tv.goToChapter(2);
    await sofa.tour.settle();
    expect(tv.now.chapter, contains('Salt and Ink'));
    await expectLater(tv.goTo('elsewhere', 0), throwsA(isA<ApiFailure>()));
  });

  sofa('the text grows and shrinks by the sizes on offer', (sofa) async {
    final tv = sofa.controls;
    tv.largerText();
    expect(tv.now.textSize, 1.1);
    tv
      ..smallerText()
      ..smallerText();
    expect(tv.now.textSize, .9);
  });

  sofa('a place counts as kept only once the server has it', (sofa) async {
    final tv = sofa.controls;
    await tv.goTo(tv.now.href, 40);
    expect(tv.now.kept, PlaceKept.notYet);
    final seen = <PlaceKept>[];
    tv.addListener(() => seen.add(tv.kept));
    final kept = tv.keepPlace();
    await sofa.tour.settle();
    expect((await kept).offset, 40);
    expect(seen.first, PlaceKept.saving);
    expect(tv.now.kept, PlaceKept.here);
    expect(tv.now.revision, (await kept).revision);
  });
}
