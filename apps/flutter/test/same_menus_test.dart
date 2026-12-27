import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';

import 'support/phone_tour.dart';
import 'support/player_tour.dart';

const _ways = [ReadingWay.focus, ReadingWay.listen, ReadingWay.page];

const _menu = [
  'Ask',
  'Talk',
  'X-Ray',
  'Contents',
  'Find in book',
  'Themes & Settings',
];
const _heard = ['Voice', 'Sleep timer'];

const _shade = 'Light or dark', _turn = 'Page turn';
const _themes = ['Perch', 'Mist', 'Parchment', 'Moss', 'Ink', 'Harbor'];
const _letters = ['Smaller', 'Larger', 'Customize'];

List<String> _buttons(WidgetTester tester) {
  final found = <String>[];
  void look(SemanticsNode node) {
    final data = node.getSemanticsData();
    if (data.hasAction(SemanticsAction.tap) && data.label.isNotEmpty) {
      found.add(data.label);
    }
    node.visitChildren((child) {
      look(child);
      return true;
    });
  }

  final owner = tester.binding.renderViews.first.owner!.semanticsOwner!;
  look(owner.rootSemanticsNode!);
  return found
      .where((name) => !{'Dismiss', 'Scrim', 'Close'}.contains(name))
      .toList();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('More and Themes & Settings are the same in every view', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    await openPlayer(tester, (player) async {
      for (final way in _ways) {
        await player.choose(way);
        await player.tap('More');
        await player.tour.settle();
        expect(_buttons(tester), [
          ..._menu,
          if (way == ReadingWay.listen) ..._heard,
        ], reason: 'More in ${way.name}');

        await player.tap('Themes & Settings');
        await player.tour.settle();
        final sheet = _buttons(tester);
        expect(sheet, [
          if (way != ReadingWay.listen) ..._letters.take(2),
          if (way == ReadingWay.page) _turn,
          _shade,
          ..._themes,
          if (way != ReadingWay.listen) _letters.last,
        ], reason: 'Themes & Settings in ${way.name}');
        expect(
          find.bySemanticsLabel('Brightness').hitTestable(),
          findsOneWidget,
          reason: way.name,
        );
        await player.back();
        await player.tour.settle();
      }
    });
    heard.dispose();
  });
}
