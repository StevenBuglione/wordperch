import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/admin_door.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/biometrics.dart';
import 'package:wordperch_playground/reader/devices/approval_prompt.dart';

const _asking = AdminApprovalRequest(
  id: 'ask',
  kind: SignedInDeviceKind.phone,
  account: 'reader',
  requestedAt: 0,
  expiresAt: 300,
);
const _long = 'a made-up long password';

extension on WidgetTester {
  Future<void> rest() async {
    for (var i = 0; i < 40; i++) {
      await pump(const Duration(milliseconds: 25));
    }
  }
}

void main() {
  Future<void> approving(
    WidgetTester tester,
    List<(int, Map<String, Object?>)> answers,
    Future<void> Function(List<String> sent) body,
  ) async {
    tester.view
      ..physicalSize = const Size(402, 874)
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final sent = <String>[];
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        sent.add((jsonDecode(request.body) as Map)['password'] as String);
        final (status, reply) = answers.removeAt(0);
        return http.Response(jsonEncode(reply), status);
      }),
    );
    addTearDown(api.close);
    await tester.pumpWidget(
      MaterialApp(
        builder: (_, child) => Overlay.wrap(child: child!),
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () => unawaited(
                askIsThisYou(
                  context,
                  AdminDoor(api, biometrics: const NoBiometrics()),
                  _asking,
                ),
              ),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.rest();
    await tester.tap(find.text('Yes, it’s me'));
    await tester.rest();
    await body(sent);
  }

  const wrong = (403, <String, Object?>{'code': 'admin_proof_rejected'});
  EditableText field(WidgetTester tester) =>
      tester.widget<EditableText>(find.byType(EditableText));

  testWidgets('a wrong password stays to be shown and corrected', (
    tester,
  ) async {
    await approving(tester, [wrong, (200, const {})], (sent) async {
      await tester.enterText(find.byType(TextField), '$_long!');
      await tester.pump();
      await tester.tap(find.text('Continue'));
      await tester.rest();
      expect(find.text('That password isn’t right.'), findsOneWidget);
      expect(field(tester).controller.text, '$_long!');
      expect(field(tester).obscureText, isTrue);
      await tester.tap(find.byTooltip('Show password'));
      await tester.pump();
      expect(field(tester).obscureText, isFalse);
      expect(field(tester).controller.text, '$_long!');
      await tester.enterText(find.byType(TextField), _long);
      await tester.pump();
      await tester.tap(find.text('Continue'));
      await tester.rest();
      expect(sent, ['$_long!', _long]);
      expect(find.byType(TextField), findsNothing);
      expect(find.text('Is this you?'), findsNothing);
    });
  });

  testWidgets('too many tries keeps the text and says how long to wait', (
    tester,
  ) async {
    final locked = (429, const <String, Object?>{'code': 'admin_locked'});
    await approving(tester, [locked], (_) async {
      await tester.enterText(find.byType(TextField), _long);
      await tester.pump();
      await tester.tap(find.text('Continue'));
      await tester.rest();
      expect(find.textContaining('Too many tries. Wait 15'), findsOneWidget);
      expect(field(tester).controller.text, _long);
    });
  });

  testWidgets('a request that is over closes the form and says so', (
    tester,
  ) async {
    await approving(
      tester,
      [
        (409, const {'code': 'conflict'}),
      ],
      (_) async {
        await tester.enterText(find.byType(TextField), _long);
        await tester.pump();
        await tester.tap(find.text('Continue'));
        await tester.rest();
        expect(find.byType(TextField), findsNothing);
        expect(find.text('Is this you?'), findsOneWidget);
      },
    );
  });

  testWidgets('every key counts while the form is still opening', (
    tester,
  ) async {
    await approving(tester, [wrong], (sent) async {
      await tester.tap(find.text('Cancel'));
      await tester.rest();
      await tester.tap(find.text('Yes, it’s me'));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 16));
      await tester.showKeyboard(find.byType(TextField));
      for (var i = 1; i <= _long.length; i++) {
        tester.testTextInput.enterText(_long.substring(0, i));
        tester.view.viewInsets = FakeViewPadding(bottom: i.isEven ? 300 : 0);
        await tester.pump(const Duration(milliseconds: 16));
      }
      await tester.rest();
      expect(field(tester).controller.text, _long);
      await tester.tap(find.text('Continue'));
      await tester.rest();
      expect(sent, [_long]);
    });
  });
}
