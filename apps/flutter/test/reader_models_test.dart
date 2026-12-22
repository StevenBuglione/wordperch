import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show AiModels;
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/data/free_models.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/ask_controller.dart';
import 'package:wordperch_playground/reader/chat/model_menu.dart';
import 'package:wordperch_playground/reader/chat/terms.dart';
import 'package:wordperch_playground/reader/components.dart';

import 'reader_ui_test.dart' show fixture;

const current = (account: 'desk', model: 'verse');
Json models() => {
  'accounts': [
    {
      'id': 'desk',
      'label': 'Desk',
      'provider': 'example',
      'monogram': 'DE',
      'costLine': 'Uses your plan',
      'privacyLine': 'Private account',
      'models': [
        {'id': 'archive', 'label': 'Verse retired', 'hint': 'Unavailable'},
        for (int i = 0; i < 100; i++) {'id': 'old$i', 'label': 'Edition $i'},
        {
          'id': 'verse',
          'label': 'Verse',
          'description': 'Long passages',
          'context': 120000,
          'tools': true,
          'reasoning': true,
          'vision': true,
          'free': true,
        },
      ],
    },
  ],
  'defaults': {'ask': choice(current)},
  'favorites': [
    for (int i = 0; i < 9; i++) {'account': 'desk', 'model': 'old$i'},
  ],
  'recent': [choice(current)],
};
http.Response ok(Object v) => http.Response(jsonEncode(v), 200);
void main() {
  test(
    'A plan account answers with its own default when a chat’s model is gone',
    () {
      final m = ChatModels(
        AiModels.fromJson({
          'accounts': [
            {
              'id': 'plan',
              'label': 'Plan',
              'provider': 'example',
              'monogram': 'P',
              'costLine': 'Uses your plan',
              'privacyLine': 'Private account',
              'models': [
                {'id': 'usual', 'label': 'Usual'},
              ],
            },
          ],
        }),
      );
      const gone = (account: 'plan', model: 'retired');
      const away = (account: 'elsewhere', model: 'retired');
      expect(m.forThread({'choice': choice(gone)})?.label, 'Usual');
      expect(m.forThread({'choice': choice(away)}), isNull);
    },
  );
  test(
    'Account and model must still match. Search uses all words and caps enabled-first results',
    () {
      final m = ChatModels(AiModels.fromJson(models()));
      expect(m.forThread(null)?.id, current);
      for (final bad in [
        (account: 'other', model: 'verse'),
        (account: 'desk', model: 'renamed'),
      ]) {
        expect(m.forThread({'choice': choice(bad)}), isNull);
      }
      final lines = m.lines(current, '', {});
      expect(lines.whereType<MoreLine>().single.count, 102);
      expect(lines.whereType<PickLine>().last.model.id, current);
      expect(
        m.lines(current, 'desk LONG', {}).whereType<PickLine>().single.model.id,
        current,
      );
      expect(
        m.lines(current, 'verse', {}).whereType<PickLine>().first.model.id,
        current,
      );
      expect(m.lines(current, 'Desk', {}).whereType<PickLine>().length, 60);
      for (int i = 9; i < 27; i++) {
        m.favorites.add((account: 'desk', model: 'old$i'));
      }
      final next = m.toggle(current);
      expect(next.length, 24);
      expect(next.last, current);
    },
  );
  test(
    'No send after cancellation, same operation when the reply is lost',
    () async {
      final sent = <Json>[];
      const thread = {
        'id': 't',
        'mode': 'ask',
        'choice': {'account': 'desk', 'model': 'verse'},
      };
      final api = fixture(
        intercept: (r) async {
          if (r.url.path.endsWith('/messages')) {
            sent.add(jsonDecode(r.body) as Json);
            if (sent.length == 1) return http.Response('', 503);
          }
          if (r.url.path.endsWith('/threads')) return ok(thread);
          return ok({'thread': thread, 'messages': <Json>[]});
        },
      );
      final c = AskController(Conversations(api, 'r'))
        ..catalog(ChatModels(AiModels.fromJson(models())));
      addTearDown(c.dispose);
      c.draft.text = 'Explain the verse';
      await c.send(consent: () async => false);
      expect(sent, isEmpty);
      expect(c.thread, isNull);
      await c.send(consent: () async => true);
      expect(c.error, isNotNull);
      expect(c.draft.text, 'Explain the verse');
      await c.send(consent: () async => true);
      expect(sent.length, 2);
      expect(sent.last, sent.first);
      expect(sent.last['operationId'], isNotEmpty);
      expect(sent.last['choice'], choice(current));
      expect(c.draft.text, isEmpty);
    },
  );
  testWidgets(
    'TV only observes the signed-in reader’s decision and stops polling on dismissal',
    (t) async {
      var approved = false;
      final reads = <String>[];
      final store = FreeModels(
        fixture(
          tv: true,
          intercept: (r) async {
            reads.add('${r.method} ${r.url.path}');
            return ok({
              'settings': {if (approved) 'openRouterFreeAcceptedAt': 1234},
            });
          },
        ),
        'r',
      );
      expect(
        store.link.toString(),
        'https://example.test/reader/?terms=openrouter',
      );
      bool? result;
      await t.pumpWidget(
        MaterialApp(
          home: Builder(
            builder: (c) => TextButton(
              onPressed: () async {
                result = await reviewTerms(c, store);
              },
              child: const Text('Review'),
            ),
          ),
        ),
      );
      Future<void> open() async {
        await t.tap(find.text('Review'));
        await t.pumpAndSettle();
        expect(find.text('Use free models'), findsNothing);
        expect(find.text('Not now'), findsOneWidget);
      }

      await open();
      await t.tap(find.text('Not now'));
      await t.pumpAndSettle();
      await t.pump(const Duration(seconds: 4));
      expect(result, false);
      expect(reads, hasLength(1));
      await open();
      approved = true;
      await t.pump(const Duration(seconds: 4));
      await t.pumpAndSettle();
      expect(result, true);
      expect(reads, List.filled(3, 'GET /api/v2/display/intelligence'));
      await expectLater(store.accept(), throwsA(isA<ApiFailure>()));
    },
  );
  for (final d in Display.values) {
    testWidgets('model search and selection ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final writes = <Json>[];
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          if (r.method == 'PUT') {
            writes.add(jsonDecode(r.body) as Json);
            return ok(writes.last);
          }
          return ok(models());
        },
      );
      Model? picked;
      await t.pumpWidget(
        DisplayScope(
          d.couch,
          child: MaterialApp(
            home: Scaffold(
              body: Builder(
                builder: (c) => TextButton(
                  onPressed: () async {
                    picked = await openModels(
                      c,
                      Conversations(api, 'r'),
                      current,
                      loaded: (_) {},
                    );
                  },
                  child: const Text('Open'),
                ),
              ),
            ),
          ),
        ),
      );
      await t.tap(find.text('Open'));
      await t.pumpAndSettle();
      expect(find.text('Verse').hitTestable(), findsOneWidget);
      if (d.couch) {
        expect(find.byIcon(Icons.star_border_rounded), findsNothing);
        await t.sendKeyEvent(LogicalKeyboardKey.select);
        await t.pumpAndSettle();
      } else {
        await t.tap(find.byTooltip('Add Verse to favorites'));
        await t.pumpAndSettle();
        expect((writes.single['favorites'] as List).last, choice(current));
        if (d.short) t.view.viewInsets = const FakeViewPadding(bottom: 284);
        await t.enterText(find.byType(TextField), 'desk verse');
        await t.pumpAndSettle();
        await t.testTextInput.receiveAction(TextInputAction.search);
        await t.pumpAndSettle();
      }
      expect(picked?.id, current);
    });
  }
}
