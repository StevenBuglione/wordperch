import 'dart:convert';

import 'package:http/http.dart' as http;

import '../data/api.dart';
import '../reader/voice/deeds.dart';
import 'sample_owner_voice.dart';

const _harborVoices = [
  ('tide', 'Tide', 'Warm and unhurried', 'en'),
  ('gull', 'Gull', 'Bright and quick', 'en'),
  ('reef', 'Reef', 'Low and steady', 'en'),
  ('marea', 'Marea', 'Soft and clear', 'es'),
  ('fjord', 'Fjord', 'Calm and precise', 'nb'),
  ('squall', 'Squall', 'Lively, with a dry edge', 'en'),
];

Json _agent(
  String id,
  String name,
  String destination, {
  String? provider,
  bool? allowed,
  String paidBy = 'NOBODY',
  List<Json> voices = const [],
  Json more = const {},
}) => {
  'id': id,
  'name': name,
  'destination': destination,
  'provider': ?provider,
  'paidBy': paidBy,
  'allowed': ?allowed,
  'languages': <String>[],
  'voices': voices,
  if (voices.isNotEmpty) 'samples': true,
  'typed': true,
  'interrupts': true,
  'actions': VoiceDeeds.can,
  ...more,
};

class SampleTalk {
  SampleTalk({bool ownersVoice = false}) {
    if (ownersVoice) agents.add(ownerVoice.agent);
  }
  final ownerVoice = SampleOwnerVoice();
  final agents = <Json>[
    _agent(
      'home',
      'Home voice',
      'voice.home.test',
      allowed: true,
      voices: [
        {'id': 'alto', 'name': 'Alto'},
        {'id': 'bass', 'name': 'Bass'},
      ],
      more: {'answeredBy': 'Claude'},
    ),
    _agent(
      'codex',
      'ChatGPT',
      'OpenAI',
      provider: 'ChatGPT',
      paidBy: 'READER',
      more: {'account': 'codex', 'problem': 'signed_out'},
    ),
    for (final (id, name) in [
      ('harbor-deep', 'Harbor Deep'),
      ('harbor-swift', 'Harbor Swift'),
    ])
      _agent(
        id,
        name,
        'talk.harbor.test',
        provider: 'Harbor',
        allowed: false,
        paidBy: 'READER',
        voices: [
          for (final (id, name, about, language) in _harborVoices)
            {
              'id': id,
              'name': name,
              'description': about,
              'language': language,
            },
        ],
      ),
  ];
  String chosen = 'home';
  bool off = false;
  String get switched => off ? 'off' : 'on';

  http.Response reply(String path, String method, String body, String? state) {
    if (state == 'restricted') return http.Response('{}', 403);
    if (path.startsWith('me/voice/actions/')) {
      final id = path.split('/').last;
      return http.Response(
        jsonEncode({
          'id': id,
          'action': id == 'studio-3' ? 'bookmark' : 'note',
          'target': id,
          'undone': method == 'DELETE',
          'undoable': method != 'DELETE',
        }),
        200,
      );
    }
    final id = path.split('/').elementAtOrNull(3);
    if (id != null) {
      final agent = agents.where((agent) => agent['id'] == id).firstOrNull;
      if (agent == null) return http.Response('{}', 404);
      if (path.endsWith('/sample')) {
        return agent['allowed'] == false
            ? http.Response('{"code":"voice_consent_required"}', 403)
            : http.Response.bytes(List.filled(144000, 0), 200);
      }
      final change = jsonDecode(body) as Json;
      if (agent['typed'] == true) agent['allowed'] = change['allowed'];
      agent['voice'] = change['voice'];
      if (change['chosen'] == true) {
        chosen = id;
      } else if (chosen == id) {
        chosen = 'home';
      }
    }
    return http.Response.bytes(
      utf8.encode(
        jsonEncode({'agents': agents, 'chosen': chosen, if (off) 'off': true}),
      ),
      200,
    );
  }
}
