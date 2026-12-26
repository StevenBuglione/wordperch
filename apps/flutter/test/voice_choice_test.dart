import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/voice/agent_choices.dart';

class _Unused implements LibrarySession {
  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

void main() {
  const w = ReaderStrings('en');

  Future<List<String?>> open(
    WidgetTester tester, {
    int Function()? answers,
    String? answeredBy,
  }) async {
    tester.view.physicalSize = const Size(402, 874);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final saved = <String?>[];
    String? voice = 'alto';
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        if (request.method == 'PUT') {
          final status = answers?.call() ?? 200;
          if (status != 200) return http.Response('{}', status);
          final asked = jsonDecode(request.body) as Map<String, dynamic>;
          saved.add(voice = asked['voice'] as String?);
        }
        return http.Response(
          jsonEncode({
            'chosen': 'codex',
            'agents': [
              {
                'id': 'codex',
                'name': 'ChatGPT',
                'destination': 'OpenAI',
                'answeredBy': ?answeredBy,
                'paidBy': 'READER',
                'languages': <Object>[],
                'voice': voice,
                'voices': [
                  for (final name in ['Alto', 'Bass', 'Tenor'])
                    {'id': name.toLowerCase(), 'name': name},
                ],
                'samples': true,
                'typed': true,
                'interrupts': true,
                'actions': <Object>[],
              },
            ],
          }),
          200,
        );
      }),
    );
    addTearDown(api.close);
    final desk = VoiceDesk(api, 'u', const VoiceAgents(agents: []));
    await tester.pumpWidget(
      MaterialApp(
        locale: const Locale('en'),
        supportedLocales: const [Locale('en')],
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Scaffold(
          body: SingleChildScrollView(child: AgentChoices(_Unused(), desk)),
        ),
      ),
    );
    await tester.pumpAndSettle();
    return saved;
  }

  Future<void> swipe(WidgetTester tester) async {
    await tester.fling(
      find.byKey(const ValueKey('voices')),
      const Offset(-120, 0),
      600,
    );
    await tester.pumpAndSettle();
  }

  testWidgets('every choice has a name and the one in use comes first', (
    t,
  ) async {
    await open(t);
    expect(find.text('Alto'), findsOneWidget);
    expect(find.text(w.voicePickAt('1', '3')), findsOneWidget);
    expect(find.text(w.voicePickInUse), findsOneWidget);
  });

  testWidgets('the voice swiped to is saved and shown as chosen', (t) async {
    final saved = await open(t);
    expect(find.text(w.voicePickInUse), findsOneWidget);
    await swipe(t);
    await t.pump(const Duration(milliseconds: 500));
    await t.pumpAndSettle();
    expect(saved, ['bass']);
    expect(find.text(w.voicePickInUse), findsOneWidget);
  });

  testWidgets('swiping past voices saves only the last one', (t) async {
    final saved = await open(t);
    await t.tap(find.byTooltip(w.voicePickNext));
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));
    await t.tap(find.byTooltip(w.voicePickNext));
    await t.pumpAndSettle();
    await t.pump(const Duration(milliseconds: 500));
    await t.pumpAndSettle();
    expect(saved, ['tenor']);
  });

  testWidgets('leaving at once still keeps the voice', (t) async {
    final saved = await open(t);
    await swipe(t);
    await t.pumpWidget(const SizedBox.shrink());
    await t.pumpAndSettle();
    expect(saved, ['bass']);
  });

  testWidgets('a voice that was not saved never looks chosen', (t) async {
    final saved = await open(t, answers: () => 503);
    await swipe(t);
    await t.pump(const Duration(milliseconds: 500));
    await t.pumpAndSettle();
    expect(saved, isEmpty);
    expect(find.text(w.voicePickInUse), findsNothing);
  });

  testWidgets(
    'the settings name the account that answers, only when another does',
    (tester) async {
      await open(tester);
      expect(find.textContaining('are answered by'), findsNothing);
      await tester.pumpWidget(const SizedBox.shrink());
      await open(tester, answeredBy: 'Claude');
      expect(find.text(w.talkAnsweredBy('Claude')), findsOneWidget);
    },
  );
}
