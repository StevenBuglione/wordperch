import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/admin_door.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/biometrics.dart';
import 'package:wordperch_playground/reader/devices/approval_prompt.dart';
import 'package:wordperch_playground/reader/empty_library.dart';

import 'support/phone_tour.dart';

const _asking = AdminApprovalRequest(
  id: 'ask',
  kind: SignedInDeviceKind.phone,
  account: 'reader',
  requestedAt: 0,
  expiresAt: 300,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> rest(WidgetTester tester) async {
    for (var i = 0; i < 40; i++) {
      await tester.pump(const Duration(milliseconds: 25));
    }
  }

  final question = find.text('Is this you?');
  final ways = <(String, Future<void> Function(WidgetTester))>[
    ('Back', (tester) => tester.binding.handlePopRoute()),
    ('Escape', (tester) => tester.sendKeyEvent(LogicalKeyboardKey.escape)),
    ('a tap beside it', (tester) => tester.tapAt(const Offset(200, 40))),
    (
      'a pull',
      (tester) => tester.timedDrag(
        question,
        const Offset(0, 500),
        const Duration(milliseconds: 300),
      ),
    ),
  ];

  for (final (way, leave) in ways) {
    testWidgets('$way answers no open approval and stops no answer', (
      tester,
    ) async {
      tester.view
        ..physicalSize = const Size(402, 874)
        ..devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final sent = <String>[];
      final answer = Completer<http.Response>();
      final api = Api(
        Uri.parse('https://reader.invalid'),
        client: MockClient((request) {
          sent.add('${request.method} ${request.url.pathSegments.last}');
          return answer.future;
        }),
      );
      addTearDown(api.close);
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: Builder(
                builder: (context) => TextButton(
                  onPressed: () => unawaited(
                    askIsThisYou(
                      context,
                      AdminDoor(api, biometrics: const NoBiometrics()),
                      _asking,
                      me: 'reader',
                    ),
                  ),
                  child: const Text('open'),
                ),
              ),
            ),
          ),
        ),
      );
      await tester.tap(find.text('open'));
      await rest(tester);
      expect(question, findsOneWidget);

      await leave(tester);
      await rest(tester);
      expect(question, findsNothing);
      expect(sent, isEmpty);

      await tester.tap(find.text('open'));
      await rest(tester);
      await tester.tap(find.text('It isn’t me. Sign it out'));
      await rest(tester);
      expect(sent, hasLength(1));

      await leave(tester);
      await rest(tester);
      expect(question, findsOneWidget);

      answer.complete(http.Response('{}', 200));
      await rest(tester);
      expect(question, findsNothing);
      expect(sent, hasLength(1));
      await tester.pump(const Duration(seconds: 6));
    });
  }

  testWidgets(
    'an answer is confirmed, and another admin is asked about by name',
    (tester) async {
      tester.view
        ..physicalSize = const Size(402, 874)
        ..devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final api = Api(
        Uri.parse('https://reader.invalid'),
        client: MockClient((_) async => http.Response('{}', 200)),
      );
      addTearDown(api.close);
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Builder(
              builder: (context) => TextButton(
                onPressed: () => unawaited(
                  askIsThisYou(
                    context,
                    AdminDoor(api, biometrics: const NoBiometrics()),
                    _asking,
                    me: 'ada',
                  ),
                ),
                child: const Text('open'),
              ),
            ),
          ),
        ),
      );
      await tester.tap(find.text('open'));
      await rest(tester);
      expect(find.text('Is this reader?'), findsOneWidget);
      expect(find.textContaining('your account'), findsNothing);
      expect(find.text('Yes, it’s reader'), findsOneWidget);

      await tester.tap(find.text('It isn’t them. Sign it out'));
      await rest(tester);
      expect(find.text('Signed out'), findsOneWidget);
      await tester.pump(const Duration(seconds: 6));
    },
  );

  testWidgets('someone without a library yet is asked too', (tester) async {
    http.Response json(Object body) => http.Response(jsonEncode(body), 200);
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {
        'me': () => json({
          'id': 'noor',
          'name': 'Noor',
          'role': 'reader',
          'libraryAvailable': false,
          'wordPerchAccount': true,
        }),
        'GET me/libraries': () => json({'libraries': <Object>[]}),
        'GET me/admin': () => json({
          'linked': true,
          'trusted': true,
          'open': true,
          'canLink': false,
          'afterCode': false,
          'unclaimed': false,
          'canAsk': false,
          'password': true,
          'passkey': false,
          'deviceSecret': false,
        }),
        'GET me/admin/requests': () => json({
          'requests': [_asking.toJson()],
        }),
      },
      (tour) async {
        await tour.settle();
        expect(find.byType(EmptyLibrary), findsOneWidget);
        expect(find.text('Is this reader?'), findsOneWidget);
      },
    );
  });
}
