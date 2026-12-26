import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/remote/card.dart';
import 'package:wordperch_playground/reader/tv/shown_card.dart';
import 'package:wordperch_playground/ui/couch/notice.dart';

import 'support/phone_tour.dart';
import 'support/tv_line.dart';
import 'support/tv_sofa.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  String card(String title) =>
      'card:${TvCard(title, 'A way made for walking.', note: 'noun').write()}';

  testWidgets('what the phone shows stands beside the words and leaves by '
      'itself', (tester) async {
    final line = TvLine();
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      final r = sofa.controls.r;
      expect(line.state['can'], contains('card'));
      sofa.controls.play();
      await tester.pump(const Duration(seconds: 1));
      line.say(card('path'));
      await sofa.tour.settle(20);
      expect(find.byType(ShownCard), findsOneWidget);
      expect(find.text('A way made for walking.'), findsOneWidget);
      expect(r.playing, isFalse);
      line.say(card('harbour'));
      await sofa.tour.settle(20);
      expect(find.byType(ShownCard), findsOneWidget);
      expect(find.text('harbour'), findsOneWidget);
      for (var i = 0; i < 15; i++) {
        await tester.pump(const Duration(seconds: 1));
      }
      expect(find.byType(ShownCard), findsNothing);
      expect(r.playing, isTrue);
      sofa.controls.pause();
      line.say(card('path'));
      await sofa.tour.settle(20);
      await tester.binding.handlePopRoute();
      await sofa.tour.settle(20);
      expect(find.byType(ShownCard), findsNothing);
      expect(sofa.session.onTv.value, isNotNull);
      expect(r.playing, isFalse);
    }, replies: line.replies(const {}));
  });

  testWidgets('a command this TV has no word for is skipped, the next is not', (
    tester,
  ) async {
    final line = TvLine();
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      final at = sofa.controls.r.offset;
      line
        ..say('from-a-newer-server')
        ..say('from-a-newer-server:{"title":"path"}');
      await sofa.tour.settle(20);
      expect(sofa.controls.r.offset, at);
      expect(sofa.controls.playing, isFalse);
      line.say('play');
      await tester.pump(const Duration(seconds: 1));
      expect(sofa.controls.playing, isTrue);
      sofa.controls.pause();
    }, replies: line.replies(const {}));
  });

  testWidgets('the phone knows that a card stands there and takes it away', (
    tester,
  ) async {
    final line = TvLine();
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      expect(line.state['can'], isNot(contains('uncard')));
      line.say('uncard');
      await sofa.tour.settle(20);
      expect(find.byType(ShownCard), findsNothing);
      sofa.controls.play();
      await tester.pump(const Duration(seconds: 1));
      line.say(card('path'));
      await sofa.tour.settle(20);
      expect(find.byType(ShownCard), findsOneWidget);
      expect(line.state['can'], contains('uncard'));
      line.say('uncard');
      await sofa.tour.settle(20);
      expect(find.byType(ShownCard), findsNothing);
      expect(line.state['can'], isNot(contains('uncard')));
      expect(sofa.controls.r.playing, isTrue);
      sofa.controls.pause();
      await sofa.tour.settle();
    }, replies: line.replies(const {}));
  });

  testWidgets('a TV says things on glass, never in a bar across the screen', (
    tester,
  ) async {
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      toast(tester.element(find.byType(Scaffold).last), 'The place is kept');
      await sofa.tour.settle();
      expect(find.byType(SnackBar), findsNothing);
      final box = tester.getRect(find.text('The place is kept'));
      expect(box.top, greaterThan(40));
      expect(box.bottom, lessThan(140));
      for (var i = 0; i < 6; i++) {
        await tester.pump(const Duration(seconds: 1));
      }
      expect(find.byType(CouchNotice), findsNothing);
    });
  });
}
