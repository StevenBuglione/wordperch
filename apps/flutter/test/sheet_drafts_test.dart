import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/reader/chats/project_sheet.dart';
import 'package:wordperch_playground/reader/notebook/page/words_sheet.dart';
import 'package:wordperch_playground/reader/remote/note.dart';

import 'support/phone_tour.dart';

const _upright = Size(402, 874), _side = Size(874, 402);

typedef _Open = Future<Object?> Function(PhoneTour tour);

final _sheets = <String, _Open>{
  'a note sent from the remote': (tour) => showTvNote(
    tour.context,
    tour.session,
    RemoteNow(const {'passage': 'The tide had turned before they noticed.'}),
  ),
  'the words of a page': (tour) => changeWords(
    tour.context,
    const PageBlock(id: 'line', text: 'What the harbour knew'),
  ),
  'an answer on a page': (tour) => writeAnswer(
    tour.context,
    const PageBlock(id: 'asked', text: 'Why did the ferry turn back?'),
  ),
  'a chat project': (tour) => showProjectSheet(
    tour.context,
    tour.session,
    (_, _, _) => fail('nothing is saved here'),
  ),
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  void draft(
    String name,
    _Open open,
    Future<void> Function(PhoneTour tour, Finder field, bool Function() left)
    look, {
    bool written = true,
  }) => testWidgets(name, (tester) async {
    await PhoneTour.run(tester, screen: _upright, (tour) async {
      var left = false;
      open(tour).then((_) => left = true).ignore();
      await tour.settle(20);
      final field = find.byType(TextField).hitTestable().first;
      if (written) await tester.enterText(field, 'Kept until I say so');
      await tour.settle(4);
      await look(tour, field, () => left);
    });
  });

  final asks = find.text('Discard your changes?');

  for (final MapEntry(key: name, value: open) in _sheets.entries) {
    for (final (way, act)
        in <(String, Future<void> Function(PhoneTour tour, Finder field))>[
          ('Back', (tour, _) => tour.tester.binding.handlePopRoute()),
          (
            'Escape',
            (tour, _) => tour.tester.sendKeyEvent(LogicalKeyboardKey.escape),
          ),
          (
            'a tap beside it',
            (tour, _) => tour.tester.tapAt(const Offset(200, 5)),
          ),
          (
            'a pull',
            (tour, field) => tour.tester.timedDragFrom(
              tour.tester.getTopLeft(field) + const Offset(20, -26),
              const Offset(0, 420),
              const Duration(milliseconds: 400),
            ),
          ),
        ]) {
      draft('$name asks before $way drops it', open, (tour, field, left) async {
        await act(tour, field);
        await tour.settle(20);
        expect(asks, findsOneWidget);
        await tour.tester.tap(find.text('Keep writing'));
        await tour.settle(20);
        expect(left(), isFalse);
        expect(find.text('Kept until I say so'), findsWidgets);

        await act(tour, field);
        await tour.settle(20);
        await tour.tester.tap(find.text('Discard'));
        await tour.settle(20);
        expect(left(), isTrue);
      });
    }

    draft('$name leaves at once when nothing was written', open, (
      tour,
      _,
      left,
    ) async {
      await tour.tester.binding.handlePopRoute();
      await tour.settle(20);
      expect(asks, findsNothing);
      expect(left(), isTrue);
    }, written: false);

    draft('$name keeps its words when the phone turns', open, (
      tour,
      _,
      left,
    ) async {
      final view = tour.tester.view;
      for (final (screen, keys) in const [
        (_side, 0.0),
        (_side, 210.0),
        (_upright, 336.0),
        (Size(402, 430), 0.0),
        (_upright, 0.0),
      ]) {
        view
          ..physicalSize = screen
          ..viewInsets = FakeViewPadding(bottom: keys);
        await tour.settle(12);
        expect(tour.tester.takeException(), isNull, reason: '$screen, $keys');
        expect(find.text('Kept until I say so'), findsWidgets);
        final field = find.text('Kept until I say so').hitTestable();
        expect(field, findsWidgets, reason: 'hidden at $screen, keys $keys');
        expect(
          tour.tester.getRect(field.first).top,
          lessThan(screen.height - keys),
        );
      }
      view.resetViewInsets();
      expect(left(), isFalse);
    });
  }
}
