import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/bar_lift.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/group_page.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/android_back.dart';
import 'support/phone_tour.dart';
import 'support/sample_browser.dart';

const _harbour = ['shelf', 'series', '12', 'The Harbour novels'];
const _android = TargetPlatformVariant({TargetPlatform.android});
const _both = TargetPlatformVariant({
  TargetPlatform.iOS,
  TargetPlatform.android,
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [Size(402, 874), Size(834, 1194)]) {
    group('at $window', () {
      late LibrarySession home;

      Future<void> run(
        WidgetTester tester,
        Future<void> Function(PhoneTour tour, SampleBrowser places) body, {
        List<String> tabs = const ['Library'],
      }) {
        final places = SampleBrowser();
        return PhoneTour.run(tester, screen: window, history: places, (
          tour,
        ) async {
          home = tour.session;
          for (final tab in tabs) {
            await tester.tap(find.bySemanticsLabel(tab).hitTestable().last);
            await tour.settle(30);
          }
          await body(tour, places);
        });
      }

      Future<void> swipe(PhoneTour tour) async {
        await tour.tester.flingFrom(
          Offset(5, window.height * .45),
          Offset(window.width * .3, 0),
          window.width * 2,
        );
        await tour.settle(30);
      }

      testWidgets('a swipe takes one step from the book to the tab', (
        tester,
      ) async {
        await run(tester, (tour, places) async {
          await tour.visit(_harbour);
          await tour.settle(30);
          await tour.visit(['book', tour.book.id]);
          await tour.settle(30);
          expect(find.byType(BookDetails), findsOneWidget);
          expect(find.bySemanticsLabel('Back').hitTestable(), findsWidgets);
          final deep = places.at;
          await swipe(tour);
          expect(find.byType(BookDetails), findsNothing);
          expect(find.byType(FrontGroup), findsOneWidget);
          expect(places.at, deep - 1);
          await swipe(tour);
          expect(find.byType(FrontGroup), findsNothing);
          expect(find.byType(FrontLibrary), findsOneWidget);
          expect(places.at, deep - 2);
        });
      }, variant: _both);

      testWidgets(
        'the mini player rises from its own edge and the page stays',
        (tester) async {
          await run(tester, (tour, places) async {
            await tour.visit(_harbour);
            await tour.settle(30);
            final bar = tester.getRect(
              find
                  .byWidgetPredicate((it) => it is HeldBar || it is BarLift)
                  .hitTestable()
                  .last,
            );
            final page = tester.getTopLeft(find.byType(FrontGroup));
            final hand = await tester.startGesture(
              Offset(bar.left + 5, bar.center.dy),
            );
            for (var i = 0; i < 6; i++) {
              await hand.moveBy(const Offset(3, -14));
              await tester.pump(const Duration(milliseconds: 16));
            }
            expect(tester.getTopLeft(find.byType(FrontGroup)), page);
            for (var i = 0; i < 6; i++) {
              await hand.moveBy(const Offset(-3, 14));
              await tester.pump(const Duration(milliseconds: 16));
            }
            await hand.up();
            await tour.settle(30);
            expect(find.byType(FrontGroup), findsOneWidget);
            expect(places.place.key, 'shelf');
          });
        },
        variant: _both,
      );

      testWidgets(
        'the browser showed its own swipe, so the page goes at once',
        (tester) async {
          await run(tester, (tour, places) async {
            await tour.visit(_harbour);
            await tour.settle(30);
            await tour.visit(['book', tour.book.id]);
            await tour.settle(30);
            final deep = places.at;
            places.swiped(-1);
            await tester.pump();
            await tester.pump();
            await tester.pump();
            expect(find.byType(BookDetails), findsNothing);
            expect(find.byType(FrontGroup), findsOneWidget);
            await tour.settle(30);
            expect(places.at, deep - 1);
            await tour.visit(['book', tour.book.id]);
            await tour.settle(30);
            expect(places.at, deep);
            places.go(-1);
            await tester.pump();
            await tester.pump(const Duration(milliseconds: 40));
            expect(find.byType(BookDetails), findsOneWidget);
            await tour.settle(30);
            expect(find.byType(BookDetails), findsNothing);
            expect(places.at, deep - 1);
          });
        },
        variant: _both,
      );

      testWidgets(
        'the reader stays under a sideways swipe and Back leaves it',
        (tester) async {
          await run(tester, (tour, places) async {
            final book = await home.catalog.book('test');
            await tour.show(ReadingPage(home, book, null));
            await tour.settle(30);
            final back = AndroidBack(tester);
            expect(await back.start(), isFalse);
            await swipe(tour);
            expect(find.byType(ReadingPage), findsOneWidget);
            await back.commit();
            await tour.settle(30);
            expect(find.byType(ReadingPage), findsNothing);
            expect(find.byType(FrontLibrary), findsOneWidget);
          });
        },
        variant: _android,
      );

      testWidgets('Back steps through the app before Android leaves it', (
        tester,
      ) async {
        final asked = <Object?>[];
        final messages = tester.binding.defaultBinaryMessenger
          ..setMockMethodCallHandler(SystemChannels.platform, (call) async {
            if (call.method == 'SystemNavigator.setFrameworkHandlesBack') {
              asked.add(call.arguments);
            }
            return null;
          });
        addTearDown(
          () =>
              messages.setMockMethodCallHandler(SystemChannels.platform, null),
        );
        await run(tester, (tour, places) async {
          tester.binding.handleAppLifecycleStateChanged(
            AppLifecycleState.resumed,
          );
          await tour.visit(_harbour);
          await tour.settle(30);
          final back = AndroidBack(tester);
          expect(await back.start(), isTrue);
          await back.pull(.4);
          expect(find.byType(FrontLibrary), findsOneWidget);
          await back.commit();
          await tour.settle(30);
          expect(find.byType(FrontGroup), findsNothing);
          expect(places.place.key, 'library');
          expect(asked.lastOrNull ?? true, isTrue);
          expect(await back.start(), isFalse);
          await back.commit();
          await tour.settle(30);
          expect(places.place.key, 'home');
          expect(asked.last, isFalse);
        });
      }, variant: _android);
    });
  }
}
