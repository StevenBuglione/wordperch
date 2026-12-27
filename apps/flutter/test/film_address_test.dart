import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/page_title.dart';
import 'package:wordperch_playground/reader/watch/history_page.dart';
import 'package:wordperch_playground/reader/watch/phone_film.dart';
import 'package:wordperch_playground/reader/watch/phone_shelf.dart';

import 'support/films.dart';
import 'support/phone_tour.dart';
import 'support/sample_browser.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(402, 874), Size(1440, 900)]) {
    for (final (path, page, titled) in const [
      (['watch', 'lamp'], PhoneFilm, 'The Lamp Room'),
      (['films'], PhoneFilmShelf, 'Films'),
      (['films', 'history'], FilmHistoryPage, 'Watch History'),
    ]) {
      testWidgets('${path.join('/')} opens from its address at $screen', (
        tester,
      ) async {
        final browser = SampleBrowser();
        await PhoneTour.run(
          tester,
          screen: screen,
          browser: true,
          history: browser,
          path: path,
          replies: FilmServer().replies,
          (tour) async {
            await tour.settle(40);
            expect(find.byType(page), findsOneWidget);
            expect(browser.place.parts, path);
            expect(tabTitle(browser.place), '$titled · WordPerch');
            browser.go(-1);
            await tour.settle(40);
            expect(find.byType(page), findsNothing);
            expect(browser.place.parts, isEmpty);
          },
        );
      });
    }
  }
}
