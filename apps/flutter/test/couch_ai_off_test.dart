import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/couch/ai_off.dart';
import 'package:wordperch_playground/reader/couch/ask_bar.dart';

import 'support/couch.dart';
import 'support/tv_line.dart';

const _line = 'Turn this on from your phone.';

const _paidByUse = {
  'defaults': {
    'ask': {'account': 'key', 'model': 'large'},
  },
  'accounts': [
    {
      'id': 'key',
      'label': 'OpenRouter',
      'provider': 'openrouter',
      'monogram': 'OR',
      'costLine': 'Paid by use',
      'privacyLine': 'Sent to OpenRouter',
      'byUse': true,
      'models': [
        {'id': 'large', 'label': 'Large'},
      ],
    },
  ],
};

void main() {
  Future<void> chats(
    WidgetTester tester,
    TvLine line,
    Future<void> Function(Couch couch) body, {
    bool costs = false,
  }) => Couch.app(
    tester,
    (couch) async {
      await couch.menu('Chats');
      await couch.settle(10);
      await body(couch);
    },
    replies: line.replies(const {})
      ..remove('GET display/me/ai/threads/${TvLine.thread}')
      ..addAll({if (costs) 'display/me/ai/models': _paidByUse}),
  );

  testWidgets(
    'a new question says where to turn it on, and follows the phone',
    (tester) async {
      final line = TvLine(ai: false);
      await chats(tester, line, (couch) async {
        await couch.along(Remote.arrowUp, 'New question', most: 9);
        await couch.press(Remote.select);
        await couch.settle(10);
        expect(find.text(_line), findsOneWidget);
        expect(find.textContaining('update WordPerch'), findsOneWidget);
        expect(find.byType(CouchAsk), findsNothing);
        line.lend(on: true);
        await couch.settle(10);
        expect(find.byType(CouchAiOff), findsNothing);
        expect(find.byType(CouchAsk), findsOneWidget);
        line.lend(on: false);
        await couch.settle(10);
        expect(find.byType(CouchAsk), findsNothing);
        expect(find.text(_line), findsOneWidget);
      });
    },
  );

  testWidgets('an earlier chat can still be read', (tester) async {
    final line = TvLine(ai: false);
    await chats(tester, line, (couch) async {
      await couch.along(
        Remote.arrowDown,
        'The missing bridge, The River Gate',
        most: 3,
      );
      await couch.press(Remote.select);
      await couch.settle(10);
      expect(find.byType(CouchAiOff), findsOneWidget);
      expect(find.byType(CouchAsk), findsNothing);
      expect(find.text('The missing bridge'), findsWidgets);
    });
  });

  testWidgets('a TV with plans only refuses a model that costs money', (
    tester,
  ) async {
    final line = TvLine(ai: true)..byUse = false;
    await chats(tester, line, costs: true, (couch) async {
      await couch.along(Remote.arrowUp, 'New question', most: 9);
      await couch.press(Remote.select);
      await couch.settle(10);
      expect(find.text(_line), findsOneWidget);
      expect(find.textContaining('costs you money each time'), findsOneWidget);
      expect(find.byType(CouchAsk), findsNothing);
      line.lend(on: true, byUse: true);
      for (
        var i = 0;
        i < 20 && find.byType(CouchAiOff).evaluate().isNotEmpty;
        i++
      ) {
        await couch.settle(10);
      }
      expect(find.byType(CouchAiOff), findsNothing);
      expect(find.byType(CouchAsk), findsOneWidget);
    });
  });

  testWidgets('a TV with plans only still asks a plan', (tester) async {
    final line = TvLine(ai: true)..byUse = false;
    await chats(tester, line, (couch) async {
      await couch.along(Remote.arrowUp, 'New question', most: 9);
      await couch.press(Remote.select);
      await couch.settle(10);
      expect(find.byType(CouchAiOff), findsNothing);
      expect(find.byType(CouchAsk), findsOneWidget);
    });
  });

  testWidgets('a server that says nothing about it changes nothing', (
    tester,
  ) async {
    await chats(tester, TvLine(), (couch) async {
      await couch.along(Remote.arrowUp, 'New question', most: 9);
      await couch.press(Remote.select);
      await couch.settle(10);
      expect(find.byType(CouchAiOff), findsNothing);
      expect(find.byType(CouchAsk), findsOneWidget);
    });
  });
}
