import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/couch.dart';

void main() {
  testWidgets('looking at Home and at books never records one as opened', (
    tester,
  ) async {
    final opened = <String>[];
    http.Response? watch(http.BaseRequest asked) {
      final path = asked.url.path;
      final opens =
          path.endsWith('/open') ||
          path.endsWith('/prepare') &&
              asked.url.queryParameters['opening'] != 'false';
      if (asked.method == 'POST' && opens) opened.add('${asked.url}');
      return null;
    }

    await Couch.app(tester, (couch) async {
      await couch.settle(40);
      await couch.along(Remote.arrowRight, 'About this book', most: 4);
      await couch.press(Remote.select);
      await couch.settle(40);
      expect(find.byType(CouchBook), findsOneWidget);
      await couch.back();
      await couch.settle();
      await couch.press(Remote.arrowDown, 2);
      await couch.press(Remote.arrowRight, 2);
      await couch.settle();
      await couch.press(Remote.select);
      await couch.settle(40);
      expect(find.byType(CouchBook), findsOneWidget);
      expect(opened, isEmpty);

      await couch.press(Remote.select);
      await couch.settle(40);
      expect(find.byType(ReadingPage), findsOneWidget);
      expect(opened, isNotEmpty);
    }, replies: {'*': watch});
  });
}
