import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../../data/api.dart';
import '../../reader/voice/conversation.dart';
import 'answers.dart';
import 'covers.dart';
import 'stage/books.dart';

class ChatPreviewState extends ChangeNotifier {
  bool _offline = false, _connected = true, failNext = false, _slow = false;
  bool get offline => _offline;
  bool get connected => _connected;
  bool get slow => _slow;

  void change({bool? offline, bool? connected, bool? fails, bool? slow}) {
    _offline = offline ?? _offline;
    _connected = connected ?? _connected;
    failNext = fails ?? failNext;
    _slow = slow ?? _slow;
    notifyListeners();
  }
}

class ChatPreviewClient extends http.BaseClient {
  ChatPreviewClient(this.inner, this.state, this.books, {this.cover}) {
    _seed();
  }
  final http.Client inner;
  final String? cover;
  final ChatPreviewState state;
  final List<Json> books;
  final _threads = <String, Json>{};
  final _messages = <String, List<Json>>{};
  final _tasks = <String, Json>{};
  final _stopped = <String>{};
  final _listeners = <StreamController<List<int>>>{};
  int _sequence = 0;
  List<Json> _recent = [
    _choice('claude', 'opus'),
    _choice('chatgpt', 'gpt-6.3'),
  ];

  static Json _choice(String account, String model) => {
    'account': account,
    'model': model,
  };

  static Json _model(
    String id,
    String label,
    String about, {
    bool thinks = true,
    bool sees = true,
    String? hint,
    String? price,
  }) => {
    'id': id,
    'label': label,
    'description': about,
    'reasoning': thinks,
    'tools': true,
    'vision': sees,
    'hint': ?hint,
    'price': ?price,
  };

  static final _accounts = <Json>[
    {
      'id': 'claude',
      'label': 'Claude',
      'provider': 'anthropic',
      'monogram': 'C',
      'costLine': 'Uses your Claude plan',
      'privacyLine': '',
      'models': [
        _model('opus', 'Opus 5.6', 'Careful with long, layered books'),
        _model('sonnet', 'Sonnet 5.6', 'Quick, and good for most questions'),
        _model('haiku', 'Haiku 5.5', 'The fastest answers', thinks: false),
        _model('fable', 'Fable 5.2', 'For the hardest questions'),
      ],
    },
    {
      'id': 'chatgpt',
      'label': 'ChatGPT',
      'provider': 'openai',
      'monogram': 'G',
      'costLine': 'Uses your ChatGPT plan',
      'privacyLine': '',
      'models': [
        _model('gpt-6.3', 'GPT-6.3', 'Strong on themes and connections'),
        _model('gpt-6.1-sol', 'GPT-6.1 Sol', 'Short, direct answers'),
      ],
    },
    {
      'id': 'openrouter',
      'label': 'OpenRouter',
      'provider': 'openrouter',
      'monogram': 'O',
      'costLine': 'You pay for each answer',
      'privacyLine': '',
      'models': [
        _model(
          'qwen',
          'Qwen3 235B',
          'Good with translated books',
          sees: false,
          hint: 'Sign in again to use this account',
        ),
        _model(
          'llama',
          'Llama 4 Maverick',
          'Plain, quick explanations',
          sees: false,
          hint: 'Sign in again to use this account',
        ),
      ],
    },
  ];

  static List<Json> _speakers(List<(String, String)> voices) => [
    for (final (name, about) in voices)
      {
        'id': name.toLowerCase(),
        'name': name,
        'description': about,
        'language': 'en',
      },
  ];

  static Json _agent(
    String id,
    String name,
    String place,
    String? provider,
    List<Json> voices, {
    String? problem,
    bool interrupts = true,
  }) => {
    'id': id,
    'name': name,
    'destination': place,
    'provider': ?provider,
    'paidBy': 'READER',
    'allowed': true,
    'languages': <String>[],
    'voices': voices,
    'voice': voices.firstOrNull?['id'],
    'samples': true,
    'typed': true,
    'interrupts': interrupts,
    'actions': <String>[],
    'problem': ?problem,
    if (problem != null) 'account': id,
  };

  final _agents = <Json>[
    _agent(
      'chatgpt',
      'ChatGPT',
      'OpenAI',
      'chatgpt',
      _speakers([
        ('Marin', 'Warm and unhurried'),
        ('Cedar', 'Low and steady'),
        ('Coral', 'Bright and quick'),
        ('Sage', 'Calm and precise'),
        ('Verse', 'Lively, with a dry edge'),
      ]),
    ),
    _agent(
      'home',
      'Home voice',
      'your server',
      null,
      _speakers([('Alto', 'Clear and light'), ('Bass', 'Deep and slow')]),
      interrupts: false,
    ),
  ];
  String speaker = 'chatgpt';

  void allow({required bool yes}) {
    for (final agent in _agents) {
      agent['allowed'] = yes;
    }
  }

  Future<http.StreamedResponse> _voices(http.BaseRequest request) async {
    final parts = request.url.pathSegments;
    final id = parts.last;
    final agent = _agents.where((a) => a['id'] == id).firstOrNull;
    if (agent != null && request is http.Request && request.body.isNotEmpty) {
      final change = jsonDecode(request.body) as Json;
      agent['voice'] = change['voice'] ?? agent['voice'];
      agent['allowed'] = change['allowed'] ?? agent['allowed'];
      if (change['chosen'] == true) speaker = id;
    }
    return _reply({'agents': _agents, 'chosen': speaker});
  }

  int get _now => DateTime.now().millisecondsSinceEpoch;

  void _seed() {
    void add(
      String id,
      String title,
      String question,
      String answer, {
      String? book,
      String? cited,
      int hours = 3,
    }) {
      final at = _now - hours * 3600000;
      final name = books.where((b) => b['id'] == book).firstOrNull?['title'];
      _threads[id] = {
        'id': id,
        'title': title,
        'mode': 'ask',
        'book': ?book,
        'bookTitle': ?name,
        'choice': _choice('claude', 'opus'),
        'createdAt': at,
        'updatedAt': at,
        'messages': 2,
      };
      _messages[id] = [
        _message(id, 'reader', question, at: at),
        _message(id, 'assistant', answer, at: at + 4000, cited: cited),
      ];
    }

    add(
      'journal',
      'Keeping track of a mystery',
      'How should I keep track of a mystery?',
      'Write down three short lists as you go: what you know, what you suspect, and the one detail that would change your mind.\n\nThe third list is the useful one. It tells you what to look for in the next chapter.',
      hours: 60,
    );
    final gate = scriptedAnswer('why does the map matter', {
      'id': 'test',
      'title': 'The River Gate',
    });
    add(
      'crossing',
      'The missing bridge',
      'Why does the old map matter?',
      gate.body,
      book: 'test',
      cited: gate.cited,
    );
  }

  Json _message(
    String thread,
    String role,
    String body, {
    int? at,
    String? cited,
    List<Json> context = const [],
    List<String> next = const [],
    String? task,
  }) => {
    'id': '$role-${++_sequence}',
    'thread': thread,
    'role': role,
    'createdAt': at ?? _now,
    'task': ?task,
    if (context.isNotEmpty) 'context': context,
    'parts': [
      {'type': 'text', 'text': body},
      if (cited != null)
        {
          'type': 'citation',
          'label': '${_threads[thread]?['bookTitle']}, chapter 1',
          'chapter': 1,
          'quote': cited,
        },
      if (next.isNotEmpty) {'type': 'followups', 'items': next},
    ],
  };

  void _tell(Json event) {
    final line = utf8.encode('${jsonEncode(event)}\n');
    for (final listener in [..._listeners]) {
      if (!listener.isClosed) listener.add(line);
    }
  }

  http.StreamedResponse _reply(Object? body, [int status = 200]) =>
      http.StreamedResponse(
        Stream.value(utf8.encode(jsonEncode(body))),
        status,
        headers: {'content-type': 'application/json'},
      );

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    final path = request.url.path.replaceFirst('/api/v2/', '');
    if (path.endsWith('books/test/cover')) {
      if (await previewCover(cover) case final bytes?) {
        return http.StreamedResponse(Stream.value(bytes), 200);
      }
    }
    if (path.startsWith('me/voice/agents') && !path.endsWith('/sample')) {
      return _voices(request);
    }
    if (path.endsWith('/sample') && path.startsWith('me/voice/')) {
      return http.StreamedResponse(Stream.value(List.filled(148000, 0)), 200);
    }
    if (await stageCover(path) case final cover?) {
      return http.StreamedResponse(Stream.value(cover), 200);
    }
    if (!path.startsWith('me/ai/')) return inner.send(standIn(request));
    if (state.offline) throw http.ClientException('offline', request.url);
    final raw = request is http.Request && request.body.isNotEmpty
        ? jsonDecode(request.body)
        : null;
    final body = raw is Json ? raw : <String, dynamic>{};
    await Future<void>.delayed(const Duration(milliseconds: 90));
    if (path == 'me/ai/tasks') {
      return _reply({'running': <Json>[], 'recent': _tasks.values.toList()});
    }
    if (path == 'me/ai/tasks/events') {
      late final StreamController<List<int>> events;
      events = StreamController(onCancel: () => _listeners.remove(events));
      _listeners.add(events);
      if (request is http.AbortableRequest) {
        unawaited(request.abortTrigger?.then((_) => events.close()));
      }
      events.add(
        utf8.encode(
          '${jsonEncode({'type': 'snapshot', 'tasks': _tasks.values.toList()})}\n',
        ),
      );
      return http.StreamedResponse(events.stream, 200);
    }
    if (path.startsWith('me/ai/tasks/')) {
      final id = path.split('/')[3];
      if (path.endsWith('/cancel')) await _stop(id);
      return _reply(_tasks[id] ?? {}, _tasks[id] == null ? 404 : 200);
    }
    if (path == 'me/ai/models') {
      return _reply({
        'accounts': state.connected ? _accounts : <Json>[],
        'defaults': {'ask': _recent.first},
        'favorites': <Json>[],
        'recent': _recent,
      });
    }
    if (path == 'me/ai/models/favorites') {
      return _reply({'favorites': body['favorites'] ?? <Json>[]});
    }
    if (path == 'me/ai/threads') {
      if (request.method == 'GET') {
        final rows = _threads.values.toList()
          ..sort(
            (a, b) => (b['updatedAt'] as int).compareTo(a['updatedAt'] as int),
          );
        return _reply({'threads': rows});
      }
      final id = 'chat-${++_sequence}';
      final book = books.where((b) => b['id'] == body['book']).firstOrNull;
      _messages[id] = [];
      return _reply(
        _threads[id] = {
          'id': id,
          'mode': 'ask',
          'title': 'New chat',
          'book': ?book?['id'],
          'bookTitle': ?book?['title'],
          'choice': body['choice'],
          'createdAt': _now,
          'updatedAt': _now,
        },
        201,
      );
    }
    if (path.startsWith('me/ai/threads/')) {
      final id = path.split('/')[3];
      final thread = _threads[id];
      if (thread == null) return _reply({'code': 'not_found'}, 404);
      if (path.endsWith('/messages')) return _ask(id, body);
      if (path.endsWith('/stop')) {
        if (thread['liveTask'] case final String task) await _stop(task);
        return _reply(_threads[id]);
      }
      if (request.method == 'DELETE') {
        _threads.remove(id);
        _messages.remove(id);
        return _reply(<String, dynamic>{});
      }
      if (request.method == 'PATCH') {
        _threads[id] = {...thread, ...body};
        if (body['choice'] case final Json picked) _use(picked);
        return _reply(_threads[id]);
      }
      return _reply({'thread': _threads[id], 'messages': _messages[id]});
    }
    return inner.send(request);
  }

  void _use(Json picked) => _recent = [
    picked,
    ..._recent.where((r) => r['model'] != picked['model']),
  ].take(4).toList();

  Future<http.StreamedResponse> _ask(String id, Json body) async {
    await Future<void>.delayed(Duration(milliseconds: state.slow ? 1800 : 260));
    if (state.failNext) {
      state.failNext = false;
      return _reply({'code': 'unavailable'}, 503);
    }
    final words = body['text'] as String;
    final context = (body['context'] as List? ?? []).cast<Json>();
    final question = _message(id, 'reader', words, context: context);
    final first = _messages[id]!.isEmpty;
    _messages[id]!.add(question);
    final task = 'task-${++_sequence}';
    if (body['choice'] case final Json picked) _use(picked);
    _threads[id] = {
      ..._threads[id]!,
      if (first) 'title': _titled(words),
      'choice': body['choice'],
      'liveTask': task,
      'updatedAt': _now,
      'messages': _messages[id]!.length,
    };
    _tasks[task] = {
      'id': task,
      'kind': 'ask',
      'status': 'running',
      'title': words,
      'thread': id,
      'startedAt': _now,
      'steps': <Json>[],
      'cancellable': true,
    };
    unawaited(_write(id, task, words));
    return _reply({'message': question, 'thread': _threads[id]});
  }

  String _titled(String words) {
    final line = words.split('\n').first;
    if (line.length <= 34) return line.replaceAll(RegExp(r'[?.]$'), '');
    return '${line.substring(0, line.lastIndexOf(' ', 34))}…';
  }

  Future<void> _write(String id, String task, String words) async {
    final book = books
        .where((b) => b['id'] == _threads[id]?['book'])
        .firstOrNull;
    final script = scriptedAnswer(words, book);
    _tell({'type': 'task', 'task': _tasks[task]});
    for (final step in script.steps) {
      if (_stopped.contains(task)) return;
      final entry = {'kind': 'reading', 'label': step, 'at': _now};
      _tell({'type': 'step', 'id': task, 'step': entry});
      _tasks[task] = {
        ..._tasks[task]!,
        'steps': [...(_tasks[task]!['steps'] as List), entry],
      };
      await Future<void>.delayed(const Duration(milliseconds: 1150));
    }
    final written = StringBuffer();
    for (final piece in RegExp(r'\S+\s*').allMatches(script.body)) {
      if (_stopped.contains(task)) {
        _finish(id, task, 'stopped', written.toString().trimRight());
        return;
      }
      written.write(piece.group(0));
      _tell({'type': 'text', 'id': task, 'delta': piece.group(0)});
      await Future<void>.delayed(
        Duration(milliseconds: piece.group(0)!.contains('\n') ? 160 : 46),
      );
    }
    await Future<void>.delayed(const Duration(milliseconds: 260));
    _finish(
      id,
      task,
      'done',
      script.body,
      cited: script.cited,
      next: script.next,
    );
  }

  void _finish(
    String id,
    String task,
    String status,
    String body, {
    String? cited,
    List<String> next = const [],
  }) {
    if (!_messages.containsKey(id)) return;
    final answer = _message(
      id,
      'assistant',
      body,
      cited: cited,
      next: next,
      task: task,
    );
    _messages[id]!.add(answer);
    _tasks[task] = {..._tasks[task]!, 'status': status, 'finishedAt': _now};
    _threads[id] = {..._threads[id]!, 'updatedAt': _now}..remove('liveTask');
    _tell({'type': 'message', 'message': answer});
    _tell({'type': 'thread', 'thread': _threads[id]});
    _tell({'type': 'task', 'task': _tasks[task]});
  }

  Future<String?> saveTalk({
    required String? thread,
    required String? book,
    required List<VoiceLine> lines,
    List<Json> moments = const [],
  }) async {
    final about = books.where((b) => b['id'] == book).firstOrNull;
    final id = thread ?? 'chat-${++_sequence}';
    final rows = _messages[id] ??= [];
    _threads[id] ??= {
      'id': id,
      'mode': 'ask',
      'title': _titled(lines.first.text),
      'book': ?about?['id'],
      'bookTitle': ?about?['title'],
      'choice': _recent.first,
      'createdAt': _now,
    };
    for (final line in lines) {
      rows.add(_message(id, line.reader ? 'reader' : 'assistant', line.text));
    }
    if (moments.isNotEmpty) {
      rows.add({
        ..._message(id, 'assistant', ''),
        'parts': [
          {'type': 'moments', 'items': moments},
        ],
      });
    }
    _threads[id] = {
      ..._threads[id]!,
      'updatedAt': _now,
      'messages': rows.length,
    };
    _tell({'type': 'thread', 'thread': _threads[id]});
    return id;
  }

  Future<void> _stop(String task) async {
    _stopped.add(task);
    await Future<void>.delayed(const Duration(milliseconds: 120));
  }
}
