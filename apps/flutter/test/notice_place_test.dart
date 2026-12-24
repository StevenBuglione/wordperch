import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/drop_split.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/floating.dart';
import 'package:wordperch_playground/ui/glass_notice.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

const _news = 'Your place changed.';
const _screen = Size(402, 874);

Finder get _notice => find.ancestor(
  of: find.text(_news),
  matching: find.byWidgetPredicate((w) => w is GlassSurface && w.heavy),
);

Rect _clear(WidgetTester tester) {
  final notice = tester.getRect(_notice);
  final stage = tester.renderObject<RenderBox>(
    find.byType(Overlay, skipOffstage: false).first,
  );
  final own = tester.renderObject(_notice);
  for (final other in Floating.over(stage, except: own)) {
    expect(other.overlaps(notice), isFalse, reason: '$other under $notice');
  }
  expect(notice.top, greaterThan(_screen.height * .3));
  expect(notice.bottom, lessThanOrEqualTo(_screen.height - 34 - 10 + .5));
  return notice;
}

Future<void> _read(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, Offset home) body, {
  int? view,
}) => PhoneTour.run(tester, screen: _screen, (tour) async {
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, null));
  await tour.settle(40);
  final home = CornerRoom.of(
    tester.element(find.byType(ViewButton)),
  ).view.center;
  if (view != null) {
    await tester.tapAt(home);
    await tour.settle(40);
    await tester.tapAt(DropSplit.middle(home, view, 1));
    await tour.settle(80);
  }
  await body(tour, home);
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A notice sits just above the tabs on Home', (tester) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      toast(tour.context, _news);
      await tour.settle(20);
      final notice = _clear(tester);
      expect(notice.top, greaterThan(_screen.height * .6));
      expect(notice.bottom, lessThan(_screen.height - 34 - 40));
    });
  });

  testWidgets('A notice sits just above the corner buttons on a page', (
    tester,
  ) async {
    await _read(tester, (tour, home) async {
      toast(tester.element(find.byType(ViewButton)), _news);
      await tour.settle(20);
      final notice = _clear(tester);
      expect(home.dy - 22 - notice.bottom, inInclusiveRange(8, 24));
    });
  });

  testWidgets('A notice takes the tone of the page it is on', (tester) async {
    await PhoneTour.run(
      tester,
      screen: _screen,
      settings: const {'reader.theme': 'paper'},
      (tour) async {
        final book = await tour.session.catalog.book('test');
        await tour.show(ReadingPage(tour.session, book, null));
        await tour.settle(40);
        final corner = Tones.of(tester.element(find.byType(ViewButton)));
        final page = tester.element(find.byType(ReadingPage));
        expect((corner, Tones.of(page)), (Tones.paper, Tones.phoneDark));
        toast(page, _news);
        await tour.settle(20);
        expect(Tones.of(tester.element(find.text(_news))), Tones.paper);
      },
    );
  });

  testWidgets('A notice in Listen covers none of the player', (tester) async {
    await _read(tester, view: 1, (tour, home) async {
      toast(tester.element(find.byType(ViewButton)), _news);
      await tour.settle(20);
      final notice = _clear(tester);
      final player = tester.getRect(find.byType(ListeningControls).first);
      expect(notice.overlaps(player), isFalse);
    });
  });

  testWidgets('A notice rises with the message box and the keyboard', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.visit(const ['ask']);
      await tour.settle(40);
      final field = find.byType(EditableText).last;
      await tester.tapAt(tester.getCenter(field));
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      await tour.settle(40);
      toast(tester.element(field), _news);
      await tour.settle(20);
      final notice = _clear(tester);
      expect(notice.bottom, lessThan(tester.getRect(field).top));
      tester.view.viewInsets = FakeViewPadding.zero;
      await tour.settle(40);
      toast(tester.element(field), _news);
      await tour.settle(20);
      expect(_clear(tester).bottom, greaterThan(notice.bottom + 100));
    });
  });

  testWidgets('A new notice takes the place of the old one', (tester) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      var gone = 0, undone = 0;
      showGlassNotice(
        tour.context,
        'Page deleted',
        action: (label: 'Undo', tap: () => undone++),
        gone: () => gone++,
      );
      await tour.settle(20);
      expect(gone, 0);
      toast(tour.context, _news);
      await tour.settle(20);
      expect(find.text('Page deleted'), findsNothing);
      expect(find.text(_news), findsOne);
      expect((gone, undone), (1, 0));
    });
  });

  testWidgets('What can be seen is only said to a screen reader', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      toastUnseen(tour.context, 'Highlighted');
      await tour.settle(20);
      expect(find.text('Highlighted'), findsNothing);
      expect(tester.takeAnnouncements().single.message, 'Highlighted');
    });
  });
}
