import '../domain/wire_values.dart';

class SampleActivity {
  final _stopped = <String>{};
  final _began = DateTime.now().millisecondsSinceEpoch;

  static const _claude = {
    'id': 'account:claude',
    'label': 'Claude',
    'model': 'Sample Sonnet',
  };
  static const _key = {
    'id': 'account:openrouter',
    'label': 'OpenRouter',
    'model': 'Sample Router',
  };

  Json _job(
    String id,
    String title,
    String mode,
    int minutes, {
    String status = 'done',
    Json provider = _claude,
    int seconds = 24,
    String? problem,
  }) {
    final started = _began - minutes * 60000;
    final live = status == 'running' && !_stopped.contains(id);
    return {
      'id': id,
      'kind': 'ask',
      'origin': 'reader',
      'status': status == 'running' && !live ? 'stopped' : status,
      'title': title,
      'thread': 'sample-$id',
      'mode': mode,
      'provider': provider,
      'steps': <Json>[],
      'startedAt': started,
      'finishedAt': live ? null : started + seconds * 1000,
      'problem': ?problem,
      if (_stopped.contains(id)) 'stoppedBy': 'reader',
      'cancellable': live,
    };
  }

  Json get list {
    final running = _job(
      'current',
      'Why does Mara keep the map?',
      'ask',
      0,
      status: 'running',
    );
    return {
      'running': [if (running['status'] == 'running') running],
      'recent': [
        if (running['status'] != 'running') running,
        _job(
          'approval',
          'The ferry timetable',
          'explain',
          14,
          status: 'refused',
          provider: _key,
          problem: 'remote_provider_consent_required',
        ),
        _job('recap', 'The River Gate so far', 'recap', 130),
        _job('quiz', 'Questions on chapter one', 'quiz', 1500, seconds: 41),
        _job('word', 'Estuary', 'word', 3100, seconds: 6),
      ],
    };
  }

  static List<Json> get readings => [
    for (final receipt in receipts)
      if (receipt['aloud'] != null) receipt,
  ];

  static List<Json> get receipts {
    final now = DateTime.now().millisecondsSinceEpoch ~/ 1000;
    return [
      {
        'id': 'recap',
        'task': 'recap',
        'model': 'Sample Sonnet',
        'destination': 'remote',
        'provider': 'claude',
        'state': 'completed',
        'time': now - 7800,
        'charge': 'allowance',
        'inputTokens': 5210,
        'outputTokens': 340,
      },
      {
        'id': 'aloud',
        'task': 'read_aloud',
        'model': 'Sample Voices',
        'destination': 'voices.example.org',
        'state': 'completed',
        'time': now - 64000,
        'charge': 'unknown',
        'aloud': {
          'book': 'The River Gate',
          'characters': 38200,
          'until': now - 61500,
          'paidBy': 'OWNER',
        },
      },
      {
        'id': 'explain',
        'task': 'explain',
        'model': 'Sample Router',
        'destination': 'remote',
        'provider': 'openrouter',
        'state': 'completed',
        'time': now - 90000,
        'charge': 'confirmed',
        'cost': 21000,
        'currency': 'USD',
        'inputTokens': 1880,
        'outputTokens': 212,
      },
      {
        'id': 'uncertain',
        'task': 'ask',
        'model': 'Sample Router',
        'destination': 'remote',
        'provider': 'openrouter',
        'state': 'unknown',
        'time': now - 190000,
        'charge': 'estimate',
        'cost': 4000,
        'currency': 'USD',
      },
    ];
  }

  Json stop(String id) {
    _stopped.add(id);
    return items(list, 'recent').firstWhere((job) => job['id'] == id);
  }
}
