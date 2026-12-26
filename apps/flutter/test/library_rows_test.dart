import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/admin/server_libraries.dart';

import 'support/author_sources.dart';
import 'support/phone_tour.dart';

const _names = ['About your authors', 'Readers can lend books'];

Future<http.Response> Function() _late(Future<void> gate, Object body) =>
    () async {
      await gate;
      return http.Response(
        jsonEncode(body),
        200,
        headers: {'content-type': 'application/json; charset=utf-8'},
      );
    };

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [Size(402, 1800), Size(1440, 1400)]) {
    testWidgets('rows keep their place while they load at $window', (
      tester,
    ) async {
      final gate = Completer<void>();
      List<Rect> places() => [
        for (final name in _names) tester.getRect(find.text(name)),
      ];
      await PhoneTour.run(
        tester,
        screen: window,
        path: const ['admin', 'libraries'],
        replies: {
          'GET admin/sources': _late(gate.future, authorSources([])),
          'GET admin/settings': _late(gate.future, {'lending': true}),
        },
        (tour) async {
          await tour.settle(20);
          final page = find.byType(ServerLibraries);
          expect(
            find.descendant(
              of: page,
              matching: find.byType(CircularProgressIndicator),
            ),
            findsNothing,
          );
          final before = places();
          expect(find.bySemanticsLabel(_names.last), findsOneWidget);
          gate.complete();
          await tour.settle(20);
          expect(places(), before);
          expect(find.text('Off'), findsOneWidget);
        },
      );
    });
  }
}
