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

  Json stop(String id) {
    _stopped.add(id);
    return items(list, 'recent').firstWhere((job) => job['id'] == id);
  }
}
