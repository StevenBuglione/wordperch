import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/agent_link.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reader_link.dart';
import 'package:wordperch_playground/reader/admin/agent_access.dart';

import 'support/phone_tour.dart';

const _phone = Size(393, 852);
final _pictures = Platform.environment['PAGE_PICTURES'];
const _link = 'https://books.example.com/reader/#/agent?code=BCDF2345';

Future<List<Json>> _keys(PhoneTour tour) async =>
    ((await tour.api.get(Operation.adminApiKeysList))['keys'] as List)
        .cast<Json>();

Future<void> _open(PhoneTour tour, String code) async {
  await tour.visit(['admin', 'keys']);
  final field = find.widgetWithText(TextField, 'Code from the agent');
  await tour.tester.enterText(field, code);
  await tour.settle(2);
  await tour.tap('Continue');
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('only a link or a code from an agent is taken', () {
    expect(agentCodeFrom(_link), 'BCDF2345');
    expect(agentCodeFrom(' bcdf-2345 '), 'BCDF2345');
    for (final other in [
      '',
      'BCDF234',
      'BCDF234O',
      'https://books.example.com/reader/#/setup?code=BCDF2345',
      'https://books.example.com/reader/?agent=BCDF2345',
      'https://books.example.com/reader/#/agent?code=../../x',
    ]) {
      expect(agentCodeFrom(other), isNull, reason: other);
    }
  });

  test('a link waits ten minutes for the admin to sign in, and once', () {
    String? kept;
    var now = 1000;
    AgentLink opened() => AgentLink(
      PairLink(read: () => kept, write: (v) => kept = v, clock: () => now),
    );
    expect(opened().receive(_link), isTrue);
    now += 500;
    final later = opened();
    expect(later.receive('https://books.example.com/reader/'), isTrue);
    expect(later.take(), 'BCDF2345');
    expect(later.take(), isNull);
    expect(opened().receive(_link), isTrue);
    now += 601;
    expect(opened().receive('https://books.example.com/reader/'), isFalse);
  });

  for (final (name, appearance, scale) in const [
    ('dark', 'DARK', 1.0),
    ('light', 'PAPER', 1.0),
    ('large', 'DARK', 2.0),
  ]) {
    testWidgets('the approval page fits, $name', (tester) async {
      await PhoneTour.run(
        tester,
        screen: _phone,
        appearance: appearance,
        textScale: scale,
        (tour) async {
          await tour.visit(['admin', 'keys']);
          if (_pictures != null) {
            await tour.photograph('$_pictures/keys-$name.png');
          }
          await _open(tour, 'BCDF2345');
          expect(tester.takeException(), isNull);
          if (_pictures != null) {
            await tour.photograph('$_pictures/agent-$name.png');
            await tester.scrollUntilVisible(
              find.text('Don’t let it in'),
              300,
              scrollable: find.byType(Scrollable).last,
            );
            await tour.settle(2);
            await tour.photograph('$_pictures/agent-end-$name.png');
          }
        },
      );
    });
  }

  testWidgets('an admin sees what an agent can do before letting it in', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      await _open(tour, 'bcdf 2345');
      expect(find.text('Agent on study'), findsOne);
      expect(find.text('30 days'), findsOne);
      expect(find.textContaining('Its access ends on'), findsOne);
      expect(find.text('Open anyone’s books, notes or chats'), findsOne);
      expect(await _keys(tour), isEmpty, reason: 'looking allows nothing');
      await tour.tap('Let it in');
      expect(find.byType(AgentApprovalPage), findsNothing);
      final key = (await _keys(tour)).single;
      expect(key['label'], 'Agent on study');
      expect(find.text('Agent on study'), findsOne);
    });
  });

  testWidgets('an agent that is turned away gets nothing', (tester) async {
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      await _open(tour, 'BCDF2345');
      await tour.tap('Don’t let it in');
      expect(find.byType(AgentApprovalPage), findsNothing);
      expect(await _keys(tour), isEmpty);
    });
  });

  testWidgets('a code nobody waits with says so', (tester) async {
    http.Response gone() => http.Response(
      '{"code":"agent_request_invalid"}',
      404,
      headers: {'content-type': 'application/json'},
    );
    await PhoneTour.run(
      tester,
      screen: _phone,
      replies: {'POST admin/agent-requests/review': gone},
      (tour) async {
        await _open(tour, 'ZZZZ9999');
        expect(find.byType(AgentApprovalPage), findsNothing);
        expect(find.textContaining('No agent is waiting'), findsOne);
      },
    );
  });
}
