import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/biometrics.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/reader/admin/owner_voices.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/i18n/language_names.dart';

const _voice = OwnerVoice(
  id: 'far',
  name_: 'Far voice',
  provider: 'Example',
  reason: 'Only one person may use it.',
  points: ['Your voice goes to Example.'],
  version: 'v7',
  on: false,
  yours: false,
);

VoiceAgentInfo _agent({VoiceProblem? problem, OwnerVoice? turnOn}) =>
    VoiceAgentInfo.fromJson({
      ...voiceNamed('Far voice', id: 'far').toJson(),
      'problem': ?problem?.wire,
      'turnOn': ?turnOn?.toJson(),
    });

void main() {
  const w = ReaderStrings('en');

  Future<({bool on, String? problem, List<String> sent})> turnOn({
    required List<(int, String)> answers,
    String? password,
  }) => runZoned(() async {
    final sent = <String>[];
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        final path = request.url.path.replaceFirst('/api/v2/', '');
        if (path == 'me/admin') {
          return http.Response(
            jsonEncode({
              'linked': true,
              'trusted': true,
              'open': false,
              'canLink': false,
              'canAsk': false,
              'password': true,
              'passkey': false,
              'deviceSecret': false,
            }),
            200,
          );
        }
        sent.add('$path ${request.body}');
        if (path == 'me/admin/open') return http.Response('{}', 200);
        final (status, code) = answers.removeAt(0);
        return http.Response(jsonEncode({'code': code}), status);
      }),
    );
    addTearDown(api.close);
    final desk = VoiceDesk(api, 'u', const VoiceAgents(agents: []));
    final done = await turnOnOwnerVoice(
      w,
      desk,
      _voice,
      (check) async => password != null && await check(password) == null,
    );
    return (on: done.on, problem: done.problem?.call(w), sent: sent);
  }, zoneValues: {Biometrics: const NoBiometrics()});

  const put = 'admin/voice/owner/far {"on":true,"agreed":"v7"}';

  test('turning a voice on sends the points that were agreed to', () async {
    final done = await turnOn(answers: [(200, '')]);
    expect((done.on, done.problem), (true, null));
    expect(done.sent, [put]);
  });

  test('an ended owner session is opened again and asked only once', () async {
    final done = await turnOn(
      answers: [(403, 'owner_required'), (200, '')],
      password: 'a synthetic password',
    );
    expect(done.on, isTrue);
    expect(done.sent.first, put);
    expect(done.sent[1], startsWith('me/admin/open '));
    expect(done.sent.last, put);
    await expectLater(
      turnOn(
        answers: [(403, 'owner_required'), (403, 'owner_required')],
        password: 'a synthetic password',
      ),
      throwsA(isA<ApiFailure>()),
    );
  });

  test('closing the password question leaves the voice off', () async {
    final done = await turnOn(answers: [(403, 'owner_required')]);
    expect((done.on, done.problem), (false, null));
    expect(done.sent, [put]);
  });

  test('a refusal says why', () async {
    final done = await turnOn(answers: [(409, 'voice_agreement_changed')]);
    expect((done.on, done.problem), (false, w.adminOwnerVoiceChanged));
  });

  test('a language is named only among voices that speak several', () {
    SpeechVoice voice(String? language) =>
        SpeechVoice(id: '$language', name_: '$language', language: language);
    List<String?> named(List<SpeechVoice> voices) => [
      for (final voice in voices) voiceLanguage(w, voices, voice),
    ];
    expect(named([voice('en'), voice('en-GB'), voice(null)]), [
      null,
      null,
      null,
    ]);
    expect(named([voice('en'), voice('es-MX'), voice('nb'), voice(null)]), [
      'English',
      'Spanish',
      null,
      null,
    ]);
  });

  test('a voice that waits for its owner is offered but never current', () {
    final waits = VoiceAgents(
      agents: [_agent(problem: VoiceProblem.off, turnOn: _voice)],
    );
    expect((waits.offered, waits.waiting?.id), (true, 'far'));
    expect((waits.current, waits.choice), (null, false));

    final beside = VoiceAgents(
      agents: [
        voiceNamed('Near voice', id: 'near'),
        ...waits.agents,
      ],
    );
    expect((beside.current?.id, beside.choice), ('near', true));

    final off = VoiceAgents(agents: [_agent(problem: VoiceProblem.off)]);
    expect((off.offered, off.waiting), (false, null));
  });
}
