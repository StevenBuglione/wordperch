import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/online_speech.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice_choices.dart';
import 'package:wordperch_playground/speech/online.dart';
import 'package:wordperch_playground/speech/speaker.dart';
import 'package:wordperch_playground/studio/fixture.dart';

class _Browser implements OnlineSpeaker {
  _Browser({this.own = true});
  final bool own;
  final said = <({String text, bool sent})>[];
  @override
  MayGoOnline mayGoOnline = OnlineSpeech.voice;
  @override
  bool online(String voice) => voice == 'cloud';
  @override
  Future<List<SpeechVoice>> voices() async => [
    if (own) (id: 'own', name: 'Nora', language: 'en-US'),
    (id: 'cloud', name: 'Cloud', language: 'en-US'),
  ];
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) async {
    final sent =
        (voice == 'cloud' || !own) && await mayGoOnline() == OnlineAnswer.yes;
    if (!own && !sent) return false;
    said.add((text: text, sent: sent));
    return true;
  }

  @override
  void stop() {}
  @override
  void dispose() {}
}

void main() {
  tearDown(() => OnlineSpeech.asks = null);

  Future<(ReadingSession, ListenController, _Browser)> listening({
    bool own = true,
    bool private = false,
    String? voice,
  }) async {
    final api = fixture(
      intercept: (request) async =>
          request.url.path.endsWith('/me/intelligence')
          ? http.Response(
              jsonEncode({
                'models': <Object>[],
                'choices': <String, Object>{},
                'bookRevision': 1,
                'bookPrivate': private,
              }),
              200,
            )
          : null,
    );
    final r = await ReadingSession.open(api, 'u', 'test', null);
    final browser = _Browser(own: own);
    final player = ListenController(r, engine: browser);
    if (voice != null) r.look.setVoice(voice);
    return (r, player, browser);
  }

  Future<void> hear(WidgetTester t, ListenController player) async {
    player.toggle();
    for (var i = 0; i < 40; i++) {
      await t.pump(const Duration(milliseconds: 5));
    }
    player.pause();
  }

  testWidgets('a browser without its own voice asks once for a whole listen', (
    t,
  ) async {
    final asked = <OnlineUse>[];
    OnlineSpeech.asks = (use) async {
      asked.add(use);
      return true;
    };
    final (r, player, browser) = await listening(own: false);
    await hear(t, player);
    expect(browser.said.length, greaterThan(1));
    expect(browser.said.every((one) => one.sent), isTrue);
    expect(asked, [OnlineUse.voice]);
    player.dispose();
    r.dispose();
  });

  testWidgets('after Not now Listen says why it is silent and can ask again', (
    t,
  ) async {
    OnlineSpeech.asks = (_) async => false;
    final (r, player, browser) = await listening(own: false);
    await hear(t, player);
    expect(browser.said, isEmpty);
    expect(
      player.error,
      'Nothing is read aloud, because this browser has only online voices.',
    );
    OnlineSpeech.asks = (_) async => true;
    await hear(t, player);
    expect(player.error, isNull);
    expect(browser.said, isNotEmpty);
    player.dispose();
    r.dispose();
  });

  testWidgets('a private book never asks and never goes online', (t) async {
    OnlineSpeech.asks = (_) async => fail('nobody is asked');
    final (r, player, browser) = await listening(own: false, private: true);
    await hear(t, player);
    expect(browser.said, isEmpty);
    expect(
      player.error,
      'This book is private, and this browser has no voice of its own.',
    );
    player.dispose();
    r.dispose();
  });

  testWidgets('a chosen online voice gives way in a private book', (t) async {
    OnlineSpeech.asks = (_) async => fail('nobody is asked');
    final (r, player, browser) = await listening(private: true, voice: 'cloud');
    await hear(t, player);
    expect(browser.said, isNotEmpty);
    expect(browser.said.any((one) => one.sent), isFalse);
    expect(player.serverFailure?.code, 'book_private');
    player.dispose();
    r.dispose();
  });

  testWidgets('a sample asks again after a no and calls no answer a fault', (
    t,
  ) async {
    var asked = 0;
    OnlineSpeech.asks = (_) async {
      asked++;
      return false;
    };
    final (r, player, browser) = await listening(own: false);
    await t.pumpWidget(
      MaterialApp(
        home: Material(
          child: SingleChildScrollView(child: VoiceChoices(player, 'Test')),
        ),
      ),
    );
    await t.pumpAndSettle();
    for (final (turn, voice) in [
      'Cloud',
      'Cloud',
      'Device default',
      'Device default',
    ].indexed) {
      await t.tap(find.bySemanticsLabel('Preview $voice'));
      await t.pumpAndSettle();
      expect(asked, turn + 1);
      expect(find.text('Couldn’t play this voice.'), findsNothing);
    }
    expect(browser.said, isEmpty);
    await t.pumpWidget(const SizedBox());
    player.dispose();
    r.dispose();
  });

  testWidgets('focus read aloud follows the same rule', (t) async {
    OnlineSpeech.asks = (_) async => fail('nobody is asked');
    final (r, player, _) = await listening(private: true);
    expect(await r.playback.mayGoOnline!(), OnlineAnswer.private);
    player.dispose();
    r.dispose();
  });

  testWidgets('the list marks an online voice and asks before it is chosen', (
    t,
  ) async {
    var yes = false;
    OnlineSpeech.asks = (_) async => yes;
    final (r, player, _) = await listening();
    await t.pumpWidget(
      MaterialApp(
        home: Material(
          child: SingleChildScrollView(child: VoiceChoices(player, 'Test')),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(find.text('en-US'), findsOneWidget);
    expect(find.text('en-US · Online'), findsOneWidget);
    await t.tap(find.text('Cloud'));
    await t.pumpAndSettle();
    expect(player.voice, isNull);
    yes = true;
    await t.tap(find.text('Cloud'));
    await t.pumpAndSettle();
    expect(player.voice, 'cloud');
    await t.pumpWidget(const SizedBox());
    player.dispose();
    r.dispose();
  });

  testWidgets('each reader is asked once for a voice and once for dictation', (
    t,
  ) async {
    late BuildContext page;
    await t.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) {
            page = context;
            return const SizedBox();
          },
        ),
      ),
    );
    final kept = DeviceStorage({});
    Future<bool> asks(String reader, OnlineUse use, String? press) async {
      final answer = kept.isolate(() => askOnlineSpeech(page, reader, use));
      await t.pumpAndSettle();
      if (press == null) {
        expect(find.byType(AlertDialog), findsNothing);
      } else {
        await t.tap(find.text(press));
        await t.pumpAndSettle();
      }
      return answer;
    }

    expect(await asks('ann', OnlineUse.voice, 'Not now'), isFalse);
    final open = kept.isolate(
      () => askOnlineSpeech(page, 'ann', OnlineUse.voice),
    );
    await t.pumpAndSettle();
    expect(
      find.text(
        'This voice is made by your browser’s maker. '
        'The text you listen to is sent there.',
      ),
      findsOneWidget,
    );
    await t.tap(find.text('Continue'));
    await t.pumpAndSettle();
    expect(await open, isTrue);
    expect(await asks('ann', OnlineUse.voice, null), isTrue);
    expect(await asks('ann', OnlineUse.dictation, 'Continue'), isTrue);
    expect(await asks('ann', OnlineUse.dictation, null), isTrue);
    expect(await asks('bob', OnlineUse.voice, 'Not now'), isFalse);
  });
}
