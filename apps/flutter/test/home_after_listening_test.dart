import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/shelves.dart';

import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';
import 'support/tv_sofa.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (device, screen, tv) in [
    ('TV', tvScreen, true),
    ('phone', const Size(393, 852), false),
  ]) {
    testWidgets('Home on a $device is read again once the voice goes on '
        'behind it', (tester) async {
      final asked = <String>[];
      http.Response? listen(http.BaseRequest request) {
        final path = request.url.path;
        if (path.endsWith('/progress') && request.method == 'PUT') {
          asked.add('place');
        }
        if (path.endsWith('/home')) asked.add('home');
        return null;
      }

      await PhoneTour.run(
        tester,
        screen: screen,
        tv: tv,
        edges: tv ? FakeViewPadding.zero : null,
        novel: SampleNovel(),
        replies: {'*': listen},
        (tour) async {
          tester
              .widget<DiscoveryView>(find.byType(DiscoveryView))
              .listen(tour.book);
          await tour.settle(30);
          expect(find.byType(ReadingPage), findsOneWidget);
          if (!tv) {
            await tester.tap(find.bySemanticsLabel('Play').hitTestable().first);
            await tour.settle(30);
          }
          asked.clear();
          if (tv) {
            await tester.binding.handlePopRoute();
          } else {
            await tester.tap(
              find.bySemanticsLabel(RegExp('Close|Back')).hitTestable().first,
            );
          }
          await tour.settle(30);
          expect(find.byType(ReadingPage), findsNothing);
          expect(find.bySemanticsLabel(RegExp('Pause')), findsWidgets);
          expect(asked, contains('home'));
        },
      );
    });
  }
}
