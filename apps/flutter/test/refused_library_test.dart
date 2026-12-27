import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/empty_library.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

http.Response _json(Object body) => http.Response(jsonEncode(body), 200);

Map<String, Object> _credentials({required bool linked}) => {
  'credentials': [
    if (linked)
      {
        'handle': 'library-kavita',
        'kind': 'library',
        'provider': 'kavita',
        'method': 'api_key',
        'title': 'Kavita',
        'state': 'needs_relink',
        'createdAt': 1798113600,
        'updatedAt': 1798113600,
      },
  ],
  'slots': [
    {
      'kind': 'library',
      'provider': 'kavita',
      'method': 'api_key',
      'title': 'Kavita',
    },
  ],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> visit(
    WidgetTester tester, {
    required bool linked,
    required void Function() check,
    bool owner = true,
  }) => PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    state: owner ? 'owner' : 'independent',
    replies: {
      'me': () => _json({
        'id': 'noor',
        'name': 'Noor',
        'role': 'reader',
        'libraryAvailable': false,
        'wordPerchAccount': true,
      }),
      'GET me/credentials': () => _json(_credentials(linked: linked)),
      'GET me/libraries': () => _json({'libraries': <Object>[]}),
    },
    (tour) async {
      await tour.settle();
      expect(find.byType(EmptyLibrary), findsOneWidget);
      check();
    },
  );

  List<String> leading(WidgetTester tester) => [
    for (final press in tester.widgetList<Press>(
      find.descendant(
        of: find.byType(EmptyLibrary),
        matching: find.byType(Press),
      ),
    ))
      if (press.feel) press.name,
  ];

  testWidgets('an owner whose library key is refused reconnects first', (
    tester,
  ) async {
    await visit(
      tester,
      linked: true,
      check: () {
        expect(leading(tester), ['Reconnect Kavita']);
        expect(find.text('Continue setup'), findsNothing);
        expect(find.text('Connect your library'), findsNothing);
        expect(find.text('Your libraries'), findsOneWidget);
      },
    );
  });

  testWidgets('an owner without a library goes on with the setup', (
    tester,
  ) async {
    await visit(
      tester,
      linked: false,
      check: () {
        expect(leading(tester), ['Continue setup']);
        expect(find.text('Connect Kavita'), findsOneWidget);
        expect(find.text('Your libraries'), findsNothing);
      },
    );
  });

  testWidgets('a reader whose library key is refused reconnects first', (
    tester,
  ) async {
    await visit(
      tester,
      linked: true,
      owner: false,
      check: () {
        expect(leading(tester), ['Reconnect Kavita']);
        expect(find.text('Your libraries'), findsNothing);
      },
    );
  });

  testWidgets('Home asks to reconnect whichever request met the refusal', (
    tester,
  ) async {
    for (final (status, code, title) in [
      (401, 'upstream_key_rejected', 'Reconnect your library'),
      (409, 'no_library', 'Reconnect your library'),
      (503, 'reader_unavailable', "Can't reach your server"),
    ]) {
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        replies: {
          'home': () => http.Response(jsonEncode({'code': code}), status),
        },
        (tour) async {
          await tour.settle();
          expect(find.text(title), findsOneWidget, reason: code);
        },
      );
    }
  });
}
