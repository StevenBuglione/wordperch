import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/ui/circle_mark.dart';
import 'package:wordperch_playground/ui/phone_tabs.dart';
import 'package:wordperch_playground/ui/symbol_view.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  Future<void> show(WidgetTester tester, Widget child, Size screen) {
    tester.view
      ..physicalSize = screen
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    return tester.pumpWidget(
      MaterialApp(
        home: ToneScope(
          Tones.paper,
          child: Material(child: Center(child: child)),
        ),
      ),
    );
  }

  const phone = Size(402, 874), wide = Size(1280, 800);

  Future<(double, SymbolWeight?)> mark(
    WidgetTester tester,
    IconData icon,
    Size screen, {
    bool glass = true,
  }) async {
    final button = circle('Do it', icon, () {}, flat: true);
    await show(tester, glass ? GlassSurface(child: button) : button, screen);
    final glyph = tester.widget<WpGlyph>(find.byType(WpGlyph));
    return (glyph.size!, glyph.stem);
  }

  testWidgets('symbols in a glass circle have the size of Apple’s', (
    tester,
  ) async {
    for (final icon in [
      Icons.add,
      Icons.tune,
      Icons.ios_share,
      Icons.check,
      Icons.search,
    ]) {
      final (size, weight) = await mark(tester, icon, phone);
      expect(size, closeTo(28, .2), reason: '$icon');
      expect(weight, SymbolWeight.medium, reason: '$icon');
    }
    for (final icon in [
      Icons.arrow_back_ios_new,
      Icons.close_rounded,
      Icons.close,
    ]) {
      final (size, _) = await mark(tester, icon, phone);
      expect(size, closeTo(33.4, .1), reason: '$icon');
    }
    expect((await mark(tester, Icons.more_horiz, phone)).$1, 22);
  });

  testWidgets('a round close button on a plain sheet has the same cross', (
    tester,
  ) async {
    Future<double> cross(Size screen) async {
      await show(tester, circle('Close', Icons.close, () {}), screen);
      return tester.widget<WpGlyph>(find.byType(WpGlyph)).size!;
    }

    expect(await cross(phone), closeTo(33.4, .1));
    expect(await cross(wide), 22);
  });

  testWidgets('wide pages and buttons without glass keep their symbols', (
    tester,
  ) async {
    for (final icon in [Icons.add, Icons.close]) {
      expect(await mark(tester, icon, wide), (22, null));
      expect(await mark(tester, icon, phone, glass: false), (22, null));
    }
  });

  for (final name in ['Notebook', 'Chats', 'Authors', 'A quiz']) {
    testWidgets('$name has no smaller symbol in a round glass button', (
      tester,
    ) async {
      final page = phonePages.firstWhere((page) => page.name == name);
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          final glass = find.byWidgetPredicate(
            (widget) => widget is GlassSurface,
          );
          final small = [
            for (final surface in glass.evaluate())
              if (surface.size case final size?
                  when size.width == size.height && size.width <= 48)
                for (final mark
                    in find
                        .descendant(
                          of: find.byElementPredicate(
                            (each) => each == surface,
                          ),
                          matching: find.byType(WpGlyph),
                        )
                        .evaluate())
                  if (mark.findAncestorWidgetOfExactType<CircleMark>() == null)
                    '${(mark.widget as WpGlyph).icon}',
          ];
          expect(glass, findsWidgets);
          expect(small, isEmpty);
        },
        screen: phone,
        state: page.state,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
      );
    });
  }

  testWidgets('the bar’s icons fill the space Apple’s do above their labels', (
    tester,
  ) async {
    DockButton tab(String title, IconData icon) =>
        (title: title, icon: icon, open: () {}, selected: title == 'Home');
    await show(
      tester,
      SizedBox(
        width: 360,
        height: 62,
        child: PhoneTabs(
          chosen: 0,
          labels: true,
          search: tab('Search', Icons.search),
          tabs: [
            tab('Home', Icons.home_outlined),
            tab('Library', Icons.auto_stories_outlined),
          ],
        ),
      ),
      phone,
    );
    double tall(WpSymbol symbol) => tester
        .getRect(
          find.byWidgetPredicate(
            (widget) => widget is SymbolView && widget.symbol == symbol,
          ),
        )
        .height;
    expect(tall(WpSymbol.homeFilled), closeTo(30.2, .1));
    expect(tall(WpSymbol.libraryFilled), closeTo(31.3, .1));
    expect(tall(WpSymbol.find), 32);
  });
}
