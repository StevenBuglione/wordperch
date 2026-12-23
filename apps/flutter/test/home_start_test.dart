import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/home_shape.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/home_outline.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/owner_page.dart';

import 'support/phone_tour.dart';

void main() {
  const screen = Size(402, 874);
  const known = {'home.shape': '1,1,2'};
  final blocks = find.descendant(
    of: find.byType(HomeOutline),
    matching: find.byType(Container),
  );
  Finder title() => find.descendant(
    of: find.byWidgetPredicate(
      (widget) => widget is Semantics && (widget.properties.header ?? false),
    ),
    matching: find.text('Home'),
  );

  setUpAll(PhoneTour.loadFonts);

  for (final scale in [1.0, 1.6]) {
    testWidgets('a slow start draws Home where Home will be at $scale', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        (t) async {
          expect(find.byType(CircularProgressIndicator), findsNothing);
          final heading = tester.getRect(title());
          final cover = tester.getRect(blocks.first);
          await tester.pump(const Duration(seconds: 8));
          await t.settle();
          expect(find.byType(HomeOutline), findsNothing);
          expect(tester.getRect(title()).topLeft, heading.topLeft);
          final real = tester.getRect(find.byType(BookCover).first);
          expect((real.top - cover.top).abs(), lessThan(1.5));
          expect((real.height - cover.height).abs(), lessThan(1.5));
          expect((real.center.dx - cover.center.dx).abs(), lessThan(1.5));
        },
        screen: screen,
        state: 'loading',
        textScale: scale,
        settings: known,
      );
    });
  }

  Future<DeviceStyle> open(WidgetTester tester, {bool still = false}) async {
    tester.view
      ..physicalSize = screen
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final style = DeviceStyle(
      await DeviceStorage({}).isolate(() => ReadingSettings.open(null)),
    );
    await tester.pumpWidget(
      MaterialApp(
        supportedLocales: readerLocales,
        locale: const Locale('en'),
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: StyleScope(
          style,
          child: Builder(
            builder: (context) => MediaQuery(
              data: MediaQuery.of(context).copyWith(disableAnimations: still),
              child: const Scaffold(body: HomeOutline(HomeShape())),
            ),
          ),
        ),
      ),
    );
    await tester.pump();
    return style;
  }

  double shown(WidgetTester tester) => tester
      .widget<Opacity>(
        find.ancestor(of: blocks.first, matching: find.byType(Opacity)).first,
      )
      .opacity;

  testWidgets('a fast start shows the title and never flashes the blocks', (
    tester,
  ) async {
    await open(tester);
    expect(title(), findsOneWidget);
    for (var i = 0; i < 4; i++) {
      expect(shown(tester), 0);
      await tester.pump(const Duration(milliseconds: 50));
    }
    await tester.pump(const Duration(milliseconds: 400));
    expect(shown(tester), 1);
  });

  testWidgets('Reduce Motion shows the blocks without moving anything', (
    tester,
  ) async {
    await open(tester, still: true);
    expect(shown(tester), 0);
    await tester.pump(const Duration(milliseconds: 260));
    expect(shown(tester), 1);
    await tester.pumpAndSettle();
    expect(tester.hasRunningAnimations, isFalse);
  });

  testWidgets('Home is remembered as counts, never as titles', (tester) async {
    await PhoneTour.run(tester, (t) async {
      final style = StyleScope.of(t.context)!;
      final shape = style.settings.homeShape!;
      expect((shape.book, shape.catchUp), (true, true));
      expect(shape.stored, matches(RegExp(r'^[01],[01],\d$')));
    }, screen: screen);
  });

  testWidgets('a slow first start names the app', (tester) async {
    await PhoneTour.run(
      tester,
      (t) async {
        expect(find.byType(HomeOutline), findsNothing);
        expect(find.text('WordPerch'), findsOneWidget);
      },
      screen: screen,
      state: 'loading',
    );
  });

  testWidgets('a phone that is signed out forgets the shape of Home', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (t) async {
        expect(find.byType(HomeOutline), findsNothing);
        expect(StyleScope.of(t.context)!.settings.homeShape, isNull);
      },
      screen: screen,
      signedOut: true,
      settings: known,
    );
  });

  testWidgets('an administrator can add books to an empty library', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (t) async {
        expect(find.text('No books yet'), findsOneWidget);
        await t.tap('Add books');
        expect(find.byType(OwnerPage), findsOneWidget);
        expect(
          tester.widget<OwnerPage>(find.byType(OwnerPage)).initial,
          'libraries',
        );
      },
      screen: screen,
      state: 'empty',
      replies: {
        'admin/overview': {
          'version': '0.1',
          'books': 0,
          'readers': 1,
          'devices': 1,
        },
      },
    );
  });

  testWidgets('a reader with an empty library gets a plain sentence', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (t) async {
        expect(find.text('Add books'), findsNothing);
        expect(
          find.text(
            'Books will appear here when they’re added to your library.',
          ),
          findsOneWidget,
        );
        expect(find.text('Check again'), findsOneWidget);
      },
      screen: screen,
      state: 'empty',
    );
  });
}
