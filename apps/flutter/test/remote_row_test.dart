import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';

import 'support/phone_tour.dart';

const _tv = {
  'deviceId': 'sample-tv',
  'device': 'Studio TV',
  'live': true,
  'mode': 'home',
  'bookId': null,
  'title': null,
  'can': ['open', 'text'],
  'field': {'id': 'field-1', 'label': 'Books and authors', 'text': ''},
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a TV with a text field and no book offers the phone to type', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        final row = find.bySemanticsLabel(RegExp('Studio TV'));
        expect(row, findsOneWidget);
        await tester.tap(row);
        await tour.settle();
        expect(find.byType(RemoteScreen), findsOneWidget);
        expect(find.text('Books and authors'), findsOneWidget);
      },
      screen: const Size(402, 874),
      replies: {
        'GET devices/now': {
          'version': 'a-1',
          'devices': [_tv],
        },
        'POST devices/sample-tv/commands': <String, Object>{},
      },
    );
  });

  testWidgets('the remote says so when its only TV is removed', (tester) async {
    final replies = <String, Object>{
      'GET devices/now': {
        'version': 'a-1',
        'devices': [_tv],
      },
      'POST devices/sample-tv/commands': <String, Object>{},
    };
    await PhoneTour.run(
      tester,
      (tour) async {
        await tester.tap(find.bySemanticsLabel(RegExp('Studio TV')));
        await tour.settle();
        replies['GET devices/now'] = {'version': 'a-2', 'devices': <Object>[]};
        await tester.pump(const Duration(seconds: 16));
        await tour.settle();
        expect(find.byType(CircularProgressIndicator), findsNothing);
        expect(find.textContaining('Studio TV'), findsWidgets);
        expect(find.text('Books and authors'), findsNothing);
      },
      screen: const Size(402, 874),
      replies: replies,
    );
  });
}
