import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/server_voice.dart';
import 'package:wordperch_playground/reader/admin/speech_service.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice_choices.dart';
import 'package:wordperch_playground/speech/audio.dart';
import 'package:wordperch_playground/speech/speaker.dart';

import 'reader_ui_test.dart' show fixture;

class _Device implements Speaker {
  final spoken = <(String, String?)>[];
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) {
    spoken.add((text, voice));
    return Completer<bool>().future;
  }

  @override
  Future<List<SpeechVoice>> voices() async => [];
  @override
  void stop() {}
  @override
  void dispose() {}
}

class _Output implements AudioOutput {
  final played = <String>[];
  AudioProgress? progress;
  Completer<bool>? playing;
  @override
  void prepare() {}
  @override
  Future<bool> play(Uint8List audio, String type, AudioProgress onProgress) {
    played.add('$type ${utf8.decode(audio)}');
    progress = onProgress;
    return (playing = Completer<bool>()).future;
  }

  @override
  void stop() {
    if (playing?.isCompleted == false) playing!.complete(false);
  }

  @override
  void dispose() => stop();
}

Json _speaker({required bool allowed}) => {
  'speakers': [
    {
      'id': 'server',
      'name': 'Home voices',
      'destination': 'voices.home:8880',
      'kept': 'Nothing',
      'paidBy': 'OWNER',
      'allowed': allowed,
    },
  ],
};

http.Response _json(Object value, [int status = 200]) => http.Response(
  jsonEncode(value),
  status,
  headers: {'content-type': 'application/json'},
);

Widget _app(Widget child) => MaterialApp(
  locale: const Locale('en'),
  supportedLocales: const [Locale('en'), Locale('es')],
  localizationsDelegates: const [
    ReaderStringsDelegate(),
    ...GlobalMaterialLocalizations.delegates,
  ],
  home: Scaffold(body: SingleChildScrollView(child: child)),
);

void main() {
  const chosen = ServerVoice('server', 'alto');

  test('a stored server voice is told apart from a device voice', () {
    final read = ServerVoice.parse(chosen.stored);
    expect((read?.speaker, read?.voice), ('server', 'alto'));
    expect(ServerVoice.parse('com.apple.voice/alto'), isNull);
    expect(ServerVoice.parse('wordperch-speech:server/'), isNull);
    expect(ServerVoice.parse(null), isNull);
  });

  test('the highlighted word follows how much audio has played', () {
    const text = 'Mara left the key.';
    String at(double fraction) {
      final word = wordAt(text, fraction)!;
      return text.substring(word.start, word.end);
    }

    expect([at(0), at(.4), at(1)], ['Mara', 'left', 'key.']);
    expect(wordAt('  ', .5), isNull);
  });

  Future<(ListenController, _Device, _Output, List<Json>)> listening(
    Future<http.Response> Function(Json passage) answer,
  ) async {
    final asked = <Json>[];
    final api = fixture(
      intercept: (request) async {
        if (!request.url.path.endsWith('/readings')) return null;
        final passage = jsonDecode(request.body) as Json;
        asked.add(passage);
        return answer(passage);
      },
    );
    final source = await ReadingSession.open(api, 'u', 'test', null);
    source.look.setVoice(chosen.stored);
    final device = _Device();
    final output = _Output();
    final player = ListenController(source, engine: device, output: output);
    return (player, device, output, asked);
  }

  testWidgets('sentences come from the server and the next are ready early', (
    t,
  ) async {
    final (player, device, output, asked) = await listening(
      (passage) async => http.Response(
        'from ${passage['start']}',
        200,
        headers: {'content-type': 'audio/mpeg'},
      ),
    );
    player.toggle();
    await t.pumpAndSettle();
    expect(device.spoken, isEmpty);
    expect(output.played, ['audio/mpeg from 0']);
    expect(asked.first['voice'], 'alto');
    expect(asked.first['speedPercent'], 100);
    expect(asked.first.containsKey('text'), isFalse);
    expect(asked.length, greaterThan(1));
    output.progress!(1);
    expect(player.highlight!.start, greaterThan(0));
    final requests = asked.length;
    output.playing!.complete(true);
    await t.pumpAndSettle();
    expect(output.played, hasLength(2));
    expect(asked.map((a) => a['start']).toSet(), hasLength(asked.length));
    expect(asked.length, lessThanOrEqualTo(requests + 1));
    player.pause();
    expect(player.playing, isFalse);
    player.dispose();
    player.r.dispose();
    await t.pump();
  });

  testWidgets('the device reads on when the server cannot', (t) async {
    final (player, device, output, asked) = await listening(
      (_) async => _json({'code': 'book_private'}, 403),
    );
    player.toggle();
    await t.pumpAndSettle();
    expect(output.played, isEmpty);
    expect(device.spoken.single.$2, isNull);
    expect(player.playing, isTrue);
    expect(player.error, isNull);
    expect(player.serverFailure?.code, 'book_private');
    expect(asked, hasLength(1));
    player.dispose();
    player.r.dispose();
    await t.pump();
  });

  testWidgets('a reader sees where text goes before allowing a voice', (
    t,
  ) async {
    final changes = <Json>[];
    final api = fixture(
      intercept: (request) async {
        final path = request.url.path;
        if (path.endsWith('/me/speech')) {
          return _json(_speaker(allowed: changes.isNotEmpty));
        }
        if (path.endsWith('/me/speech/server')) {
          changes.add(jsonDecode(request.body) as Json);
          return _json(_speaker(allowed: changes.last['allowed'] == true));
        }
        if (path.endsWith('/voices')) {
          return _json({
            'voices': [
              {'id': 'alto', 'name': 'Alto', 'language': 'en'},
            ],
          });
        }
        return null;
      },
    );
    final source = await ReadingSession.open(api, 'u', 'test', null);
    final player = ListenController(
      source,
      engine: _Device(),
      output: _Output(),
    );
    await t.pumpWidget(_app(VoiceChoices(player, 'Atlas')));
    await t.pumpAndSettle();
    const w = ReaderStrings('en');
    expect(find.text(w.listenServerSends('voices.home:8880')), findsOneWidget);
    expect(find.text(w.listenServerPrivate), findsOneWidget);
    expect(find.text('Alto'), findsNothing);
    await t.tap(find.text(w.listenServerAllow));
    await t.pumpAndSettle();
    expect(changes.single, {
      'allowed': true,
      'destination': 'voices.home:8880',
    });
    expect(find.text('Alto'), findsOneWidget);
    await t.tap(find.text(w.listenServerStop));
    await t.pumpAndSettle();
    expect(changes.last['allowed'], isFalse);
    expect(find.text('Alto'), findsNothing);
    player.dispose();
    player.r.dispose();
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('the owner connects a service and learns why one is refused', (
    t,
  ) async {
    final sent = <Json>[];
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((request) async {
        if (request.method == 'PUT') {
          sent.add(jsonDecode(request.body) as Json);
          return _json({'code': 'speech_key_rejected'}, 502);
        }
        return _json({
          'address': '',
          'hasKey': false,
          'hasCertificate': false,
          'model': '',
          'voices': <String>[],
        });
      }),
    );
    await t.pumpWidget(_app(SpeechServicePanel(api)));
    await t.pumpAndSettle();
    const w = ReaderStrings('en');
    expect(find.text(w.adminSpeechNone), findsOneWidget);
    await t.tap(find.text(w.adminSpeechConnect));
    await t.pumpAndSettle();
    await t.enterText(
      find.byKey(const ValueKey('address')),
      'http://voices.home:8880',
    );
    await t.enterText(find.byKey(const ValueKey('voices')), 'nova, echo');
    await t.tap(find.text(w.commonSave));
    await t.pumpAndSettle();
    expect(sent.single, {
      'address': 'http://voices.home:8880',
      'model': '',
      'voices': ['nova', 'echo'],
    });
    expect(find.text(w.adminSpeechKeyRejected), findsOneWidget);
  });
}
