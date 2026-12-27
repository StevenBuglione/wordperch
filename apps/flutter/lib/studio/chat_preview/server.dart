import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../../data/api.dart';
import '../../reader/voice/conversation.dart';
import '../sample_owner_voice.dart';
import '../sample_speech.dart';
import 'answered.dart';
import 'answers.dart';
import 'cards.dart';
import 'chats.dart';
import 'covers.dart';
import 'heavy.dart';
import 'memory.dart';
import 'projects.dart';
import 'stage/books.dart';
import 'tables.dart';
import 'thinking/scripts.dart';

enum SampleHistory {
  none,
  one,
  many,
  heavy,
  heavyLoose,
  heavyGone,
  heavyBare,
  tables,
}

class ChatPreviewState extends ChangeNotifier {
  SampleHistory _history = SampleHistory.many;
  SampleHistory get history => _history;
  set history(SampleHistory value) {
    if (_history == value) return;
    _history = value;
    notifyListeners();
  }

  ThinkingReplay? replay;
  bool answered = false, coming = false;
  bool _offline = false, _connected = true, failNext = false, _slow = false;
  bool lateCovers = false, projects = false;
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
    state.addListener(_restock);
  }
  final http.Client inner;
  final String? cover;
  final ChatPreviewState state;
  final List<Json> books;
  final memory = SampleMemory();
  final projects = SampleProjects();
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
      'privacyLine': 'Sent to Anthropic under your account’s settings',
      'models': [
        _model('opus', 'Opus 5.6', 'Most capable for ambitious work'),
        _model('sonnet', 'Sonnet 5.6', 'Efficient for everyday tasks'),
        _model(
          'haiku',
          'Haiku 5.5',
          'Fastest for quick answers',
          thinks: false,
        ),
        _model('fable', 'Fable 5.2', 'For your toughest challenges'),
      ],
    },
    {
      'id': 'chatgpt',
      'label': 'ChatGPT',
      'provider': 'openai',
      'monogram': 'G',
      'costLine': 'Uses your ChatGPT plan',
      'privacyLine': 'Sent to OpenAI under your account’s settings',
      'models': [
        _model('gpt-6.3', 'GPT-6.3', 'Latest frontier agentic model'),
        _model('gpt-6.1-sol', 'GPT-6.1 Sol', 'Fast and affordable model'),
      ],
    },
    {
      'id': 'openrouter',
      'label': 'OpenRouter',
      'provider': 'openrouter',
      'monogram': 'O',
      'costLine': 'You pay for each answer',
      'privacyLine': 'Paid models keep nothing. Free ones may keep what’s sent',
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
    if (provider != null) 'account': id,
  };

  final _agents = <Json>[
    _agent(
      'chatgpt',
      'ChatGPT',
      'OpenAI',
      'ChatGPT',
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
  final ownerVoice = SampleOwnerVoice();

  void own() => _agents.add(ownerVoice.agent);

  void allow({required bool yes}) {
    for (final agent in _agents) {
      agent['allowed'] = yes;
    }
  }

  bool keepsVoices = true;
  int samples = 0;

  Future<http.StreamedResponse> _voices(http.BaseRequest request) async {
    final parts = request.url.pathSegments;
    final id = parts.last;
    final agent = _agents.where((a) => a['id'] == id).firstOrNull;
    if (agent != null && request is http.Request && request.body.isNotEmpty) {
      if (!keepsVoices) return _reply({'code': 'unavailable'}, 503);
      final change = jsonDecode(request.body) as Json;
      agent['voice'] = change['voice'] ?? agent['voice'];
      if (agent['typed'] == true) {
        agent['allowed'] = change['allowed'] ?? agent['allowed'];
      }
      if (change['chosen'] == true) speaker = id;
    }
    return _reply({'agents': _agents, 'chosen': speaker});
  }

  Future<http.StreamedResponse> _notebook(http.BaseRequest request) async {
    if (state.offline) throw http.ClientException('offline', request.url);
    if (request is http.Request && request.method == 'POST') {
      final grade = jsonDecode(request.body) as Json;
      sampleCards.graded(grade['reviewId'] as String);
      return _reply({'review': grade});
    }
    final reply = await http.Response.fromStream(await inner.send(request));
    final page = jsonDecode(reply.body) as Json;
    return _reply({
      ...page,
      'notes': [...sampleCards.notes, ...page['notes'] as List],
    });
  }

  int get _now => DateTime.now().millisecondsSinceEpoch;

  SampleHistory? _stocked;

  void _restock() {
    if (_stocked == state.history) return;
    _seed();
  }

  void _seed() {
    _stocked = state.history;
    _threads.clear();
    _messages.clear();
    if (state.answered) return answeredChats.forEach(_answered);
    if (state.history == SampleHistory.none) return;
    final shape = switch (state.history) {
      SampleHistory.heavy => HeavyShape.book,
      SampleHistory.heavyLoose => HeavyShape.loose,
      SampleHistory.heavyGone => HeavyShape.gone,
      SampleHistory.heavyBare => HeavyShape.bare,
      _ => null,
    };
    if (shape != null) {
      for (final row in heavyRows(shape, _now)) {
        final id = row['id'] as String;
        _threads[id] = {...row, 'choice': _choice('claude', 'opus')};
        _messages[id] = [
          _message(
            id,
            'reader',
            row['title'] as String,
            at: row['updatedAt'] as int,
          ),
          _message(
            id,
            'assistant',
            (row['preview'] as String).split(' · ').skip(1).join(' · '),
            at: row['updatedAt'] as int,
          ),
        ];
      }
      return;
    }
    void add(SampleChat chat, {String? cited}) {
      final at = _now - chat.minutes * 60000;
      final about = [
        for (final id in chat.books)
          if (id == coverless.id)
            {'id': id, 'title': coverless.title}
          else
            {'id': id, 'title': _title(id)},
      ];
      _threads[chat.id] = {
        'id': chat.id,
        'title': chat.title,
        'mode': 'ask',
        'book': ?about.firstOrNull?['id'],
        'bookTitle': ?about.firstOrNull?['title'],
        if (about.length > 1) 'books': about,
        if (chat.pinned) 'pinned': true,
        'choice': _choice('claude', 'opus'),
        'createdAt': at,
        'updatedAt': at,
        'preview': tablePreviews[chat.id] ?? _preview(chat.turns.last.answer),
        'messages': chat.turns.length * 2,
      };
      _messages[chat.id] = [
        for (final (i, turn) in chat.turns.indexed) ...[
          _message(
            chat.id,
            'reader',
            turn.ask,
            at: at - (chat.turns.length - 1 - i) * chat.apart * 60000,
          ),
          _message(
            chat.id,
            'assistant',
            turn.answer,
            at: at - (chat.turns.length - 1 - i) * chat.apart * 60000 + 4000,
            cited: cited,
            from: i == chat.turns.length - 1 ? chat.from : null,
          ),
        ],
      ];
    }

    final gate = scriptedAnswer('why does the map matter', {
      'id': 'test',
      'title': 'The River Gate',
    });
    add(bridgeChat(gate.body), cited: gate.cited);
    if (state.history == SampleHistory.one) return;
    if (state.history == SampleHistory.tables) return tableChats.forEach(add);
    sampleChats.forEach(add);
    if (state.projects) gather();
  }

  void _answered(AnsweredChat chat) {
    _threads[chat.id] = {
      'id': chat.id,
      'title': chat.question,
      'mode': 'ask',
      'book': 'test',
      'bookTitle': _title('test'),
      'choice': _choice('chatgpt', 'gpt-6.3'),
      'createdAt': _now,
      'updatedAt': _now,
      'preview': chat.question,
      'messages': 2,
    };
    _messages[chat.id] = [
      _message(chat.id, 'reader', chat.question),
      {
        ..._message(chat.id, 'assistant', ''),
        'parts': state.coming ? chat.parts : asInstalled(chat.parts),
      },
    ];
  }

  String _title(String id) =>
      books.where((b) => b['id'] == id).firstOrNull?['title'] as String? ??
      'A book';

  String _preview(String answer) => 'Ask · ${answer.split('\n').first}';

  Json _message(
    String thread,
    String role,
    String body, {
    int? at,
    String? cited,
    SampleOrigin? from,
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
      if (role == 'assistant' && thread == 'tables')
        for (final (label, quote) in tableSources)
          {'type': 'citation', 'label': label, 'quote': ?quote},
      if (cited != null)
        {
          'type': 'citation',
          'label': '${_threads[thread]?['bookTitle']}, chapter 1',
          'chapter': 1,
          'quote': cited,
        },
      if (from != null)
        {
          'type': 'citation',
          'origin': 'chat',
          'label': from.title,
          'thread': from.thread,
          'messageId': 'answer',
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

  void hangUp() {
    for (final listener in [..._listeners]) {
      unawaited(listener.close());
    }
    _listeners.clear();
  }

  http.StreamedResponse _reply(Object? body, [int status = 200]) =>
      http.StreamedResponse(
        Stream.value(utf8.encode(jsonEncode(body))),
        status,
        headers: {'content-type': 'application/json'},
      );

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    final path = request.url.path
        .replaceFirst('/api/v2/', '')
        .replaceFirst('display/me/ai/', 'me/ai/');
    if (path.endsWith('books/test/cover')) {
      if (state.lateCovers) {
        await Future<void>.delayed(const Duration(seconds: 6));
      }
      if (await previewCover(cover) case final bytes?) {
        return http.StreamedResponse(Stream.value(bytes), 200);
      }
    }
    if (path.startsWith('admin/voice/owner/')) {
      return _reply({
        'ownerVoices': [ownerVoice.turn(on: true)],
      });
    }
    if (path.startsWith('me/voice/agents') && !path.endsWith('/sample')) {
      return _voices(request);
    }
    if (path.endsWith('/sample') && path.startsWith('me/voice/')) {
      samples++;
      return http.StreamedResponse(Stream.value(sampleSpeech), 200);
    }
    if (await stageCover(path) case final cover?) {
      return http.StreamedResponse(Stream.value(cover), 200);
    }
    if (path == 'notebook' || path == 'notebook/review') {
      return _notebook(request);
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
    if (path.startsWith('me/ai/books/')) {
      if (state.slow) {
        await Future<void>.delayed(const Duration(milliseconds: 2600));
      }
      return _space(request, path);
    }
    if (path.startsWith('me/ai/projects')) {
      return state.projects
          ? _projects(request, path, body)
          : _reply({'code': 'not_found'}, 404);
    }
    if (path.startsWith('me/ai/known/')) {
      final id = path.split('/')[3];
      if (request.method == 'DELETE' && projects.forget(id)) {
        return http.StreamedResponse(const Stream.empty(), 204);
      }
      if (state.failNext) return _reply({'code': 'unavailable'}, 503);
      Json? line;
      if (request.method == 'DELETE') {
        memory.forget(id);
      } else {
        line = memory.correct(id, body['text'] as String);
      }
      _tell({'type': 'space', 'book': 'test'});
      return line == null
          ? http.StreamedResponse(const Stream.empty(), 204)
          : _reply(line);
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
        if (state.slow) {
          await Future<void>.delayed(const Duration(milliseconds: 2600));
        }
        final wanted = request.url.queryParameters['q'];
        final about = request.url.queryParameters['book'];
        final within = request.url.queryParameters['project'];
        final rows =
            [
              for (final row in _threads.values.where(
                (row) =>
                    (about == null || row['book'] == about) &&
                    (within == null || row['project'] == within),
              ))
                if (wanted == null)
                  row
                else if (_found(row, wanted) case final hit?)
                  {...row, if (hit.isNotEmpty) 'match': hit},
            ]..sort(
              (a, b) =>
                  (b['updatedAt'] as int).compareTo(a['updatedAt'] as int),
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
          if (projects.of(body['project'] as String?) case final held?) ...{
            'project': held['id'],
            'projectName': held['name'],
          },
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
        _threads[id] = {
          ...thread,
          for (final entry in body.entries)
            if (entry.value != null && entry.key != 'project')
              entry.key: entry.value,
        };
        if (body['project'] case final String to) _move(id, to);
        if (body['choice'] case final Json picked) _use(picked);
        return _reply(_threads[id]);
      }
      return _reply({'thread': _threads[id], 'messages': _messages[id]});
    }
    return inner.send(request);
  }

  void _move(String id, String to) {
    final row = {..._threads[id]!}
      ..remove('project')
      ..remove('projectName');
    final held = projects.of(to);
    if (held != null) projects.hold(held, row['book'] as String?);
    _threads[id] = {
      ...row,
      if (held != null) ...{'project': held['id'], 'projectName': held['name']},
    };
  }

  List<Json> _within(Object? project) => [
    for (final row in _threads.values)
      if (row['project'] == project) row,
  ];

  Json? thread(String id) => _threads[id];

  Json project(String id) => _project(projects.of(id)!);

  Json _project(Json row) =>
      projects.wire(row, _title, _within(row['id']).length);

  http.StreamedResponse _projects(
    http.BaseRequest request,
    String path,
    Json body,
  ) {
    if (state.failNext) return _reply({'code': 'unavailable'}, 503);
    final parts = path.split('/');
    if (parts.length == 3) {
      return request.method == 'POST'
          ? _reply(_project(projects.make(body)), 201)
          : _reply({'projects': projects.rows.map(_project).toList()});
    }
    final row = projects.of(parts[3]);
    if (row == null) return _reply({'code': 'ai_project_not_found'}, 404);
    if (parts.last == 'space') {
      return _reply(projects.space(_project(row), _within(row['id'])));
    }
    if (parts.last == 'known') {
      projects.forgetAll();
      return http.StreamedResponse(const Stream.empty(), 204);
    }
    if (request.method == 'DELETE') {
      final gone = request.url.queryParameters['chats'] == 'delete';
      for (final chat in _within(row['id'])) {
        gone ? _threads.remove(chat['id']) : _move(chat['id'] as String, '');
      }
      projects.rows.remove(row);
      return http.StreamedResponse(const Stream.empty(), 204);
    }
    projects.change(row, body);
    return _reply(_project(row));
  }

  void gather() {
    projects.seed();
    for (final id in SampleProjects.waterChats) {
      if (_threads.containsKey(id)) _move(id, SampleProjects.water);
    }
    final answer = _messages[SampleProjects.compared]?.last;
    if (answer == null) return;
    answer['parts'] = [
      ...answer['parts'] as List,
      for (final book in ['v1', 'test'])
        {
          'type': 'citation',
          'origin': 'book',
          'book': book,
          'label': _title(book),
        },
    ];
  }

  http.StreamedResponse _space(http.BaseRequest request, String path) {
    final book = path.split('/')[3];
    if (state.failNext) return _reply({'code': 'unavailable'}, 503);
    if (request.method == 'DELETE') {
      memory.forgetAll();
      _tell({'type': 'space', 'book': book});
      return http.StreamedResponse(const Stream.empty(), 204);
    }
    final about = [
      for (final row in _threads.values)
        if (row['book'] == book) row,
    ];
    return _reply({
      ...memory.space(book, _title(book), [
        for (final row in about)
          if (row['project'] == null) row,
      ]),
      'moved': [
        for (final held in projects.rows)
          if (about.where((row) => row['project'] == held['id']).length
              case final chats when chats > 0)
            {'project': held['id'], 'name': held['name'], 'chats': chats},
      ],
    });
  }

  void learn() {
    memory.learn();
    _tell({'type': 'space', 'book': 'test'});
  }

  String? _found(Json row, String words) {
    final wanted = words.toLowerCase();
    for (final message in _messages[row['id']] ?? const <Json>[]) {
      final parts = (message['parts'] as List).cast<Json>();
      for (final part in parts.where((p) => p['type'] == 'text')) {
        for (final line in (part['text'] as String).split('\n')) {
          if (line.toLowerCase().contains(wanted)) return line;
        }
      }
    }
    return (row['title'] as String).toLowerCase().contains(wanted) ? '' : null;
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

  Future<void> _replay(String id, String task, ThinkingReplay replay) async {
    final ThinkingReplay(:script, :until) = replay;
    var now = 0;
    Future<bool> reach(int at) async {
      if (until != null && at <= until) return true;
      while (until != null || now < at) {
        if (_stopped.contains(task) || state.replay != replay) return false;
        final step = until == null ? math.min(50, at - now) : 50;
        await Future<void>.delayed(Duration(milliseconds: step));
        now += step;
      }
      return true;
    }

    void stopped() => _finish(
      id,
      task,
      script.problem.code == 'ai_task_stopped' ? 'stopped' : 'failed',
      '',
      work: script.saved(until: until ?? now),
      elapsed: until ?? now,
      problem: script.problem,
    );
    final cut = script.stops;
    for (final (:at, :part) in script.moments) {
      if (cut != null && at > cut) break;
      if (!await reach(at)) return stopped();
      _tell(
        part['type'] == 'reasoning'
            ? {
                'type': 'reasoning',
                'id': task,
                'delta': part['text'],
                if (part['source'] != 'raw') 'source': part['source'],
              }
            : {
                'type': 'tool',
                'id': task,
                'call': {
                  for (final MapEntry(:key, :value) in part.entries)
                    if (key != 'type' && value != 'running') key: value,
                },
              },
      );
    }
    if (!await reach(cut ?? script.answers) || cut != null) return stopped();
    for (final piece in RegExp(r'\S+\s*').allMatches(script.body)) {
      if (_stopped.contains(task)) break;
      _tell({'type': 'text', 'id': task, 'delta': piece.group(0)});
      if (until == null) {
        await Future<void>.delayed(const Duration(milliseconds: 46));
      }
    }
    _finish(
      id,
      task,
      'done',
      script.body,
      work: script.saved(),
      cited: script.cited,
      next: script.next,
      parts: script.parts,
    );
  }

  Future<void> _write(String id, String task, String words) async {
    final book = books
        .where((b) => b['id'] == _threads[id]?['book'])
        .firstOrNull;
    final script = scriptedAnswer(words, book);
    _tell({'type': 'task', 'task': _tasks[task]});
    if (state.replay case final replay?) return _replay(id, task, replay);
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
    List<Json> work = const [],
    int? elapsed,
    List<Json>? parts,
    ({String code, String text})? problem,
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
    answer['parts'] = [
      ...work,
      for (final part in parts ?? (answer['parts'] as List).cast<Json>())
        if (elapsed == null || part['text'] != '') part,
      if (elapsed != null)
        {'type': 'problem', 'code': problem?.code, 'message': problem?.text},
    ];
    if (elapsed != null) answer['elapsedMs'] = elapsed;
    _messages[id]!.add(answer);
    _tasks[task] = {..._tasks[task]!, 'status': status, 'finishedAt': _now};
    _threads[id] = {
      ..._threads[id]!,
      'updatedAt': _now,
      'preview': _preview(body),
    }..remove('liveTask');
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
