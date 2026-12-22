import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/voice/sampler.dart';
import 'package:wordperch_playground/reader/voice/voice_picker.dart';

import 'reader_voice_test.dart' show Device, homeVoice, w;
import 'review_test.dart' show button;

final _agent = homeVoice(
  allowed: true,
  voices: [
    const SpeechVoice(
      id: 'tide',
      name_: 'Tide',
      description: 'Warm and unhurried',
      language: 'en',
    ),
    for (var i = 2; i < 30; i++) SpeechVoice(id: 'v$i', name_: 'Voice $i'),
  ],
);

Future<void> beat(WidgetTester t) async {
  for (var i = 0; i < 6; i++) {
    await t.pump();
  }
}

void main() {
  late Device audio;
  late List<Json> asked;
  late List<Completer<http.Response>> replies;
  late VoiceSampler sampler;

  void prepare() {
    audio = Device();
    asked = [];
    replies = [];
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((request) {
        asked.add({
          'agent': request.url.pathSegments.reversed.elementAt(1),
          ...jsonDecode(request.body) as Json,
        });
        replies.add(Completer());
        return replies.last.future;
      }),
    );
    sampler = VoiceSampler(
      VoiceDesk(api, 'u', VoiceAgents(agents: [_agent])),
      () => audio,
    );
    addTearDown(api.close);
  }

  void answer(int at) => replies[at].complete(
    http.Response.bytes(Uint8List.fromList(List.filled(8, at)), 200),
  );

  Future<List<String?>> show(
    WidgetTester t, {
    String? current,
    bool hears = true,
    bool still = false,
  }) async {
    prepare();
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = Size(Display.phone.w, Display.phone.h);
    addTearDown(t.view.reset);
    final used = <String?>[];
    String? shown = current;
    var saved = current;
    await t.pumpWidget(
      MaterialApp(
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('es')],
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context).copyWith(disableAnimations: still),
          child: child!,
        ),
        home: Scaffold(
          body: StatefulBuilder(
            builder: (_, change) => SingleChildScrollView(
              child: VoicePicker(
                _agent,
                saved,
                sampler: hears ? sampler : null,
                browse: (id) => shown = id,
                use: () => change(() => used.add(saved = shown)),
              ),
            ),
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    return used;
  }

  Future<void> swipe(WidgetTester t) async {
    await t.fling(find.byType(PageView), const Offset(-180, 0), 900);
    for (var i = 0; i < 12; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
  }

  testWidgets('swiping reaches a voice, and only Use sets it', (t) async {
    final used = await show(t);
    expect(find.text(w.voiceOwn), findsOneWidget);
    expect(find.text(w.voicePickInUse), findsOneWidget);
    await swipe(t);
    expect(find.text('Tide'), findsOneWidget);
    expect(find.text('Warm and unhurried, en'), findsOneWidget);
    expect(find.text(w.voicePickAt('2', '30')), findsOneWidget);
    expect(used, isEmpty);
    expect(asked, isEmpty);
    await t.tap(find.text(w.voicePickUse('Tide')));
    await t.pumpAndSettle();
    expect(used, ['tide']);
    expect(find.text(w.voicePickInUse), findsOneWidget);
    await swipe(t);
    expect(find.text(w.voicePickUse('Voice 2')), findsOneWidget);
  });

  testWidgets('it opens on the voice in use and lists them all', (t) async {
    await show(t, current: 'v20', still: true);
    expect(find.text('Voice 20'), findsOneWidget);
    await t.tap(find.byTooltip(w.voicePickNext));
    await t.pumpAndSettle();
    expect(find.text('Voice 21'), findsOneWidget);
    await t.tap(find.text(w.voicePickAt('22', '30')));
    await t.pumpAndSettle();
    await t.scrollUntilVisible(
      find.text('Voice 3'),
      -200,
      scrollable: find
          .descendant(
            of: find.byType(BottomSheet),
            matching: find.byType(Scrollable),
          )
          .first,
    );
    await t.tap(find.text('Voice 3'));
    await t.pumpAndSettle();
    expect(find.text(w.voicePickAt('4', '30')), findsOneWidget);
    expect(find.text(w.voicePickUse('Voice 3')), findsOneWidget);
  });

  testWidgets('after one tap, each voice swiped to is heard once', (t) async {
    await show(t);
    await swipe(t);
    expect(asked, isEmpty);
    await t.tap(button(w.voicePickHear('Tide')));
    await beat(t);
    expect(asked, [
      {'agent': 'server', 'voice': 'tide', 'language': 'en'},
    ]);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    answer(0);
    await beat(t);
    expect(audio.samples.single, everyElement(0));
    audio.drains.last();
    await beat(t);
    await swipe(t);
    await t.pump(const Duration(seconds: 1));
    expect(asked.last['voice'], 'v2');
    answer(1);
    await beat(t);
    expect(audio.samples, hasLength(2));
    await t.tap(button(w.voicePickStop('Voice 2')));
    await beat(t);
    expect(sampler.active, isFalse);
    await t.tap(find.byTooltip(w.voicePickPrevious));
    await t.pump(const Duration(seconds: 1));
    await t.pump(const Duration(seconds: 1));
    expect(asked, hasLength(2));
    await t.tap(button(w.voicePickHear('Tide')));
    await beat(t);
    expect((asked.length, audio.samples.length), (2, 3));
  });

  testWidgets('a voice passed by is never asked for or played', (t) async {
    await show(t);
    final before = sampler.hear(_agent, 'tide', 'en');
    await beat(t);
    final skipped = sampler.hear(_agent, 'v2', 'en');
    final last = sampler.hear(_agent, 'v3', 'en');
    await beat(t);
    expect(asked, hasLength(1));
    answer(0);
    await beat(t);
    expect([for (final one in asked) one['voice']], ['tide', 'v3']);
    answer(1);
    await Future.wait([before, skipped, last]);
    expect(audio.samples.single, everyElement(1));
  });

  testWidgets('a refusal is explained and can be tried again', (t) async {
    await show(t);
    for (final (code, status, words) in [
      ('intelligence_limit_daily', 429, w.voicePickLimit),
      ('voice_failed', 502, w.listenVoicesFailed),
    ]) {
      await t.tap(button(w.voicePickHear(w.voiceOwn)));
      await beat(t);
      replies.last.complete(http.Response('{"code":"$code"}', status));
      await t.pumpAndSettle();
      expect(find.text(words), findsOneWidget, reason: code);
    }
    expect(audio.samples, isEmpty);
  });

  testWidgets('without samples the voices can still be chosen', (t) async {
    final used = await show(t, hears: false);
    expect(button(w.voicePickHear(w.voiceOwn)), findsNothing);
    await t.tap(find.byTooltip(w.voicePickNext));
    await t.pumpAndSettle();
    await t.tap(find.text(w.voicePickUse('Tide')));
    await t.pumpAndSettle();
    expect(used, ['tide']);
    expect(asked, isEmpty);
  });

  testWidgets('leaving stops the sound', (t) async {
    await show(t);
    unawaited(sampler.hear(_agent, null, 'en'));
    await beat(t);
    sampler.dispose();
    answer(0);
    await beat(t);
    expect((audio.samples.length, audio.releases), (0, 1));
  });
}
