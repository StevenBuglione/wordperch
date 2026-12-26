import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/drop_split.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/focus/frame.dart';
import 'package:wordperch_playground/reader/listen_passage.dart';
import 'package:wordperch_playground/reader/listening_stage.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

const _upright = Size(402, 874),
    _sideways = Size(874, 402),
    _wide = Size(1194, 834);

Future<void> _turn(PhoneTour tour, Size screen) async {
  final edges = switch (screen) {
    _sideways => const FakeViewPadding(left: 59, right: 59, bottom: 21),
    _upright => const FakeViewPadding(top: 59, bottom: 34),
    _ => const FakeViewPadding(top: 24, bottom: 20),
  };
  tour.tester.view
    ..physicalSize = screen
    ..padding = edges
    ..viewPadding = edges;
  await tour.settle(20);
}

Future<void> _choose(PhoneTour tour, int place) async {
  final tester = tour.tester;
  final home = CornerRoom.of(
    tester.element(find.byType(ViewButton)),
  ).view.center;
  await tester.tapAt(home);
  await tour.settle(40);
  await tester.tapAt(DropSplit.middle(home, place, 1));
  await tour.settle(80);
}

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour) body,
) => PhoneTour.run(tester, screen: _upright, (tour) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, null));
  await tour.settle(40);
  await body(tour);
});

enum _View {
  focus(2),
  listen(1),
  page(0);

  const _View(this.place);
  final int place;

  bool get shown => switch (this) {
    focus => find.byType(FocusFrame).evaluate().isNotEmpty,
    page => find.byType(PageBody).hitTestable().evaluate().isNotEmpty,
    listen => find.byType(ListeningStage).evaluate().isNotEmpty,
  };

  Object kept(WidgetTester tester) => switch (this) {
    focus => tester.widget<FocusFrame>(find.byType(FocusFrame)).r,
    listen => tester.widget<ListeningStage>(find.byType(ListeningStage)).player,
    page => tester.state(find.byType(PageBody)),
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final view in _View.values) {
    for (final sheet in [null, 'Contents', 'Find in book']) {
      final over = sheet == null ? '' : ' under $sheet';
      testWidgets('turning the phone keeps ${view.name}$over', (tester) async {
        await _open(tester, (tour) async {
          if (view != _View.page) await _choose(tour, view.place);
          expect(view.shown, isTrue);
          final kept = view.kept(tester);
          if (sheet != null) {
            await tour.tap('More');
            await tour.tap(sheet);
          }
          for (final screen in [_sideways, _upright, _wide, _upright]) {
            await _turn(tour, screen);
            expect(tester.takeException(), isNull, reason: '$screen');
            expect(find.byType(ErrorWidget), findsNothing);
            expect(view.kept(tester), same(kept), reason: '$screen');
          }
          if (sheet != null) {
            await tester.binding.handlePopRoute();
            await tour.settle(20);
          }
          expect(view.shown, isTrue);
        });
      });
    }
  }

  testWidgets('the passage read along with stays open when turned', (
    tester,
  ) async {
    await _open(tester, (tour) async {
      await _choose(tour, _View.listen.place);
      await tour.tap('Review passage');
      expect(find.byType(ListenPassage), findsOneWidget);
      for (final screen in [_sideways, _upright, _wide, _upright]) {
        await _turn(tour, screen);
        expect(find.byType(ListenPassage), findsOneWidget, reason: '$screen');
      }
    });
  });

  testWidgets('Focus after listening turns with the phone', (tester) async {
    await _open(tester, (tour) async {
      await _choose(tour, _View.listen.place);
      await _choose(tour, 2);
      expect(_View.focus.shown, isTrue);
      for (final screen in [_sideways, _upright, _wide, _upright]) {
        await _turn(tour, screen);
        expect(tester.takeException(), isNull, reason: '$screen');
        expect(find.byType(ErrorWidget), findsNothing);
      }
      expect(_View.focus.shown, isTrue);
    });
  });
}
