import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/admin/voice_service.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/panel.dart';
import 'package:wordperch_playground/reader/voice/status.dart';
import 'package:wordperch_playground/reader/voice/talk.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'reader_voice_test.dart' show Device, Socket, at, homeVoice, offered, w;
import 'review_test.dart' show button;

Widget _app(Widget child) => MaterialApp(
  locale: const Locale('en'),
  supportedLocales: const [Locale('en'), Locale('es')],
  localizationsDelegates: const [
    ReaderStringsDelegate(),
    ...GlobalMaterialLocalizations.delegates,
  ],
  home: Scaffold(body: SingleChildScrollView(child: child)),
);

http.Response _json(Object value, [int status = 200]) =>
    http.Response(jsonEncode(value), status);

void main() {
  late Device audio;
  late Socket wire;
  final sound = Uint8List(480);

  Future<Conversation> talking(
    WidgetTester t, {
    VoiceAgentInfo? agent,
    VoiceActions actions = const {},
  }) async {
    audio = Device();
    wire = Socket();
    final talk = Conversation(
      () async => wire,
      audio,
      agent ?? homeVoice(),
      actions: actions,
      language: 'en-GB',
    );
    addTearDown(talk.dispose);
    await talk.start(at);
    wire.say({
      'type': 'connected',
      'numbered': true,
      'actions': talk.agent.actions,
    });
    await t.pump();
    return talk;
  }

  void speaking(int answer) {
    wire
      ..say({'type': 'speaking', 'answer': answer})
      ..incoming.add(sound)
      ..say({
        'type': 'answer',
        'text': 'Answer $answer. ',
        'final': false,
        'answer': answer,
      });
  }

  testWidgets('a stopped answer is never heard or read again', (t) async {
    final talk = await talking(t);
    talk.type('One?');
    speaking(1);
    await t.pump();
    expect(audio.samples, hasLength(1));
    final silences = audio.silences;
    talk.interrupt();
    expect(audio.silences, greaterThan(silences));
    expect(talk.playing, isFalse);
    talk.type('Two?');
    speaking(1);
    speaking(2);
    wire.say({'type': 'stopped', 'answer': 2});
    speaking(1);
    speaking(2);
    await t.pump();
    expect(audio.samples, hasLength(1));
    expect(talk.lines.last.text, 'Two?');
    speaking(3);
    await t.pump();
    expect(audio.samples, hasLength(2));
    expect(talk.lines.last.text, 'Answer 3. ');
    talk.interrupt();
  });

  testWidgets('stopping twice waits for both to be confirmed', (t) async {
    final talk = await talking(t);
    talk.type('One?');
    speaking(1);
    await t.pump();
    talk.interrupt();
    talk.type('Two?');
    talk.interrupt();
    talk.type('Three?');
    wire.say({'type': 'stopped', 'answer': 1});
    speaking(2);
    await t.pump();
    expect(audio.samples, hasLength(1));
    wire.say({'type': 'stopped', 'answer': 2});
    speaking(3);
    await t.pump();
    expect(audio.samples, hasLength(2));
    talk.interrupt();
  });

  testWidgets('only an action the voice declares and the app offered runs', (
    t,
  ) async {
    var kept = 0;
    Future<bool> keep() async => ++kept == 1;
    final talk = await talking(
      t,
      agent: homeVoice(actions: ['bookmark', 'rewind']),
      actions: {'bookmark': keep},
    );
    final open = wire.sent.first as Map;
    expect(open['actions'], ['bookmark']);
    expect(open['agent'], 'server');
    expect(open['language'], 'en-GB');
    wire.say({'type': 'action', 'action': 'rewind', 'turn': 1});
    await t.pump();
    expect(talk.acted, isNull);
    wire.say({'type': 'action', 'action': 'bookmark', 'turn': 1});
    await t.pump();
    expect((kept, talk.outcome(w)), (1, w.voiceBookmarked));
    wire.say({'type': 'action', 'action': 'bookmark', 'turn': 2});
    await t.pump();
    expect(talk.outcome(w), w.voiceBookmarkFailed);

    final plain = await talking(t, actions: {'bookmark': keep});
    expect((wire.sent.first as Map).containsKey('actions'), isFalse);
    wire.say({'type': 'action', 'action': 'bookmark', 'turn': 1});
    await t.pump();
    expect((kept, plain.acted), (2, null));
  });

  testWidgets('a voice that only hears speech never offers typing', (t) async {
    final talk = await talking(t, agent: homeVoice(typed: false));
    await t.pumpWidget(_app(TalkPanel(talk, 'The Lantern')));
    await t.pumpAndSettle();
    expect(find.byType(TextField), findsNothing);
    expect(button('Speak'), findsOneWidget);
    audio.permission = Completer<bool>()..complete(false);
    await talk.speak();
    await t.pumpAndSettle();
    expect((talk.canType, talk.canSpeak), (false, false));
    expect(find.text(w.voiceMicNeeded), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('a refusal says what the reader can do about it', (t) async {
    for (final (code, words) in [
      ('book_private', w.voiceBookPrivate),
      ('passage_out_of_reach', w.voiceOutOfReach),
      ('voice_consent_required', w.voiceAgreeFirst('Home voice')),
      ('voice_unavailable', w.studyVoiceAccountDenied('Home voice')),
    ]) {
      final talk = await talking(t);
      wire.say({'type': 'denied', 'code': code, 'reason': 'No'});
      await t.pump();
      expect(talk.status(w), words);
      expect(audio.capture, isNull);
    }
  });

  testWidgets(
    'the reader agrees to where their voice goes before a talk opens',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(Display.phone.w, Display.phone.h);
      addTearDown(t.view.reset);
      const bass = SpeechVoice(id: 'bass', name_: 'Bass');
      final changes = <Json>[];
      VoiceAgentInfo voice({required bool allowed}) =>
          homeVoice(allowed: allowed, voices: [bass], actions: ['bookmark']);
      final api = fixture(
        intercept: (request) async {
          final path = request.url.path;
          if (path.endsWith('/voice/agents')) {
            return offered([voice(allowed: changes.isNotEmpty)]);
          }
          if (path.endsWith('/voice/agents/server')) {
            changes.add(jsonDecode(request.body) as Json);
            return offered([voice(allowed: true)], chosen: 'server');
          }
          return null;
        },
      );
      addTearDown(api.close);
      audio = Device();
      wire = Socket();
      var starts = 0;
      await t.pumpWidget(
        VoiceScope((agent) {
          starts++;
          return Conversation(() async => wire, audio, agent);
        }, child: ReaderApplication(api)),
      );
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      await click(t, 'Reading mode');
      await click(t, 'Talk');
      await t.pumpAndSettle();
      expect(starts, 0);
      for (final line in [
        'Home voice',
        w.voiceGoes('voice.home:8000'),
        w.voiceKept('Nothing'),
        w.voiceNeverKept,
        w.voiceBookmarks,
      ]) {
        expect(find.text(line), findsOneWidget, reason: line);
      }
      await click(t, 'Bass');
      await click(t, w.voiceAllow);
      await t.pumpAndSettle();
      expect(changes.single, {
        'allowed': true,
        'destination': 'voice.home:8000',
        'chosen': true,
        'voice': 'bass',
      });
      expect((starts, audio.capture), (1, null));
      expect(find.text(w.voiceGoes('voice.home:8000')), findsOneWidget);
      await t.tap(find.text(w.voiceOptions));
      await t.pumpAndSettle();
      expect(audio.releases, 1);
      expect(find.text(w.voiceStopSending('voice.home:8000')), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  test('an older server still offers its one voice', () async {
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient(
        (request) async => request.url.path.endsWith('/voice')
            ? _json({'available': true, 'account': 'Its voice'})
            : _json({'code': 'not_found'}, 404),
      ),
    );
    final desk = (await VoiceDesk.open(api, 'u'))!;
    expect(desk.offer.current?.name_, 'Its voice');
    expect(desk.offer.choice, isFalse);
  });

  test('Talk is offered only when a voice can be used', () {
    VoiceAgentInfo off(String id) => VoiceAgentInfo(
      id: id,
      name_: id,
      destination: 'away',
      paidBy: PluginPayer.nobody,
      problem: VoiceProblem.signedOut,
      languages: const [],
      voices: const [],
      typed: true,
      interrupts: true,
      actions: const [],
    );
    expect(VoiceAgents(agents: [off('a')], chosen: 'a').current, isNull);
    final both = VoiceAgents(agents: [off('a'), homeVoice()], chosen: 'a');
    expect(both.current?.id, 'server');
    expect(both.choice, isFalse);
  });

  testWidgets('the owner connects a live voice, tests it and sets the first', (
    t,
  ) async {
    final sent = <(String, Json)>[];
    var refuse = true;
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((request) async {
        final path = request.url.path.split('/admin/').last;
        if (request.method != 'GET') {
          final body = request.body.isEmpty ? '{}' : request.body;
          sent.add((path, jsonDecode(body) as Json));
        }
        if (path == 'voice/test') {
          return _json({
            'answer': 'By the river.',
            'spoken': true,
            'millis': 840,
          });
        }
        if (request.method == 'PUT' && path == 'voice' && refuse) {
          refuse = false;
          return _json({'code': 'voice_key_rejected'}, 502);
        }
        return _json({
          'address': sent.length > 1 ? 'ws://voice.home:8000/v1' : '',
          'hasKey': false,
          'hasCertificate': false,
          'model': '',
          'voices': <String>[],
          'agents': [
            for (final id in ['server', 'hello-talk'])
              {'id': id, 'name': 'Voice $id', 'destination': id},
          ],
        });
      }),
    );
    await t.pumpWidget(_app(VoiceServicePanel(api)));
    await t.pumpAndSettle();
    expect(find.text(w.adminVoiceNone), findsOneWidget);
    expect(find.text(w.adminVoiceTest), findsNothing);
    for (final expected in [w.adminSpeechKeyRejected, null]) {
      await t.tap(find.text(w.adminVoiceConnect));
      await t.pumpAndSettle();
      await t.enterText(
        find.byKey(const ValueKey('address')),
        'ws://voice.home:8000/v1',
      );
      await t.enterText(find.byKey(const ValueKey('voices')), 'alto, bass');
      await t.tap(find.text(w.commonSave));
      await t.pumpAndSettle();
      if (expected != null) expect(find.text(expected), findsOneWidget);
    }
    expect(sent.last.$1, 'voice');
    expect(sent.last.$2, {
      'address': 'ws://voice.home:8000/v1',
      'model': '',
      'voices': ['alto', 'bass'],
    });
    expect(find.text(w.adminSpeechKeyRejected), findsNothing);
    await t.tap(find.text(w.adminVoiceTest));
    await t.pumpAndSettle();
    expect(
      find.text(w.adminVoiceTested('0.8', 'By the river.')),
      findsOneWidget,
    );
    await t.tap(find.text('Voice hello-talk'));
    await t.pumpAndSettle();
    expect(sent.last.$1, 'voice/first');
    expect(sent.last.$2, {'agent': 'hello-talk'});
    await t.pumpWidget(const SizedBox.shrink());
  });
}
