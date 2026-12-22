import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/data/task_feed.dart';
import 'package:wordperch_playground/domain/chat_answer.dart';
import 'package:wordperch_playground/domain/task_state.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/ask_controller.dart';
import 'package:wordperch_playground/reader/chat/transcript.dart';
import 'package:wordperch_playground/reader/components.dart';

import 'library_test.dart' show click;
import 'reader_chats_test.dart' show saved;

const provider = {
  'id': 'desk',
  'monogram': 'DE',
  'model': 'Verse',
  'label': 'Desk',
  'account': 'your plan',
};
const task = {
  'id': 'job',
  'kind': 'ask',
  'title': 'The crossing',
  'status': 'running',
  'startedAt': 1000,
  'provider': provider,
};
const answer = {
  'id': 'response',
  'thread': 'ferry',
  'createdAt': 4000,
  'role': 'assistant',
  'task': 'job',
  'provider': provider,
  'elapsedMs': 3000,
  'sent': {'passages': 1, 'notes': 2, 'destination': 'Desk'},
  'parts': [
    {'type': 'text', 'text': 'The boat sailed away.'},
    {'type': 'citation', 'label': 'Ch. 2 · The boat'},
    {
      'type': 'followups',
      'items': ['Who sailed it?', 'What time?', 'Why?', 'Hidden fourth'],
    },
  ],
};
const question = {
  'id': 'q',
  'thread': 'ferry',
  'role': 'reader',
  'createdAt': 1000,
  'parts': [
    {'type': 'text', 'text': 'Where is the boat?'},
  ],
  'context': [
    {'kind': 'selection', 'label': 'Selection', 'quote': 'The hull creaked.'},
  ],
};

void main() {
  test(
    'stream decoder handles fragmented Unicode, malformed and bounded frames',
    () async {
      final parts = utf8.encode(
        'bad frame\n\n{"type":"text","delta":"É 🌊"}\n{"type":"ping"}',
      );
      final lines = await splitLines(
        Stream.fromIterable(parts.map((v) => [v])),
      ).map(utf8.decode).toList();
      expect(lines, [
        'bad frame',
        '{"type":"text","delta":"É 🌊"}',
        '{"type":"ping"}',
      ]);
      await expectLater(
        splitLines(
          Stream.value(List.filled(1024 * 1024 + 1, 98)),
        ).drain<void>(),
        throwsA(isA<ApiFailure>()),
      );
    },
  );
  test('step changes, queued labels, saved disclosure and capped history', () {
    final state = TaskState();
    state.apply({
      'type': 'snapshot',
      'tasks': [task],
    });
    void step(String label, int at) => state.apply({
      'type': 'step',
      'id': 'job',
      'step': {'label': label, 'at': at},
    });
    step('Reading', 1000);
    step('Reading', 1100);
    step('Writing', 2000);
    final t = state.tasks['job']!;
    expect((t['steps'] as List).length, 2);
    expect(
      (t['steps'] as List).cast<Map<String, dynamic>>().first['endedAt'],
      2000,
    );
    expect(stepsLine(t, 7000), 'Writing · 0:06');
    final wrote = {
      ...t,
      'status': 'done',
      'steps': [
        {'label': 'Writing', 'at': 2000, 'endedAt': 7000},
      ],
    };
    expect(stepsLine(wrote, 7000), isNull);
    Json call(String tool, String result, [String state = 'done']) => {
      'type': 'tool_call',
      'tool': tool,
      'result': result,
      'state': state,
    };
    expect(
      lookedUp({
        'role': 'assistant',
        'parts': [
          call('recap', 'Chapters 1–16'),
          call('get_chapter', '2,069 words'),
          call('get_chapter', '2,015 words'),
          call('search_book', '15 matches'),
          call('list_notes', '', 'failed'),
        ],
      }),
      'Read chapters 1–16, searched the book, opened 2 chapters',
    );
    expect(lookedUp({'role': 'assistant', 'parts': <Json>[]}), isNull);
    expect(
      stepsLine({
        ...task,
        'status': 'queued',
        'queue': {'position': 2},
      }, 7100),
      'Waiting for its turn, 2 ahead',
    );
    expect(
      answerLine(answer, null),
      'Verse · your plan · 3 s · 1 passage and 2 notes sent to Desk',
    );
    expect(
      answerLine(answer, null, short: true),
      'Verse · your plan · 3 s · 3 items sent to Desk',
    );
    for (int i = 0; i < 60; i++) {
      state.apply({
        'type': 'task',
        'task': {...task, 'id': 'done$i', 'startedAt': i, 'status': 'done'},
      });
    }
    expect(state.tasks.length, 51);
    expect(state.tasks['done0'], isNull);
    expect(state.tasks['job'], isNotNull);
  });
  test('reconnect reads a fresh snapshot and sign-out ends the feed', () async {
    final ended = Completer<void>();
    final live = Completer<void>();
    final calls = <String>[];
    final readers = <String?>[];
    final api = Api(
      Uri.parse('https://reader.test'),
      client: MockClient((r) async {
        calls.add('${r.method} ${r.url.pathSegments.last}');
        readers.add(r.headers['X-WordPerch-Reader']);
        if (r.url.path.endsWith('/events')) {
          return http.Response('{"type":"snapshot","tasks":[]}\n', 200);
        }
        if (calls.length == 1) return http.Response('', 503);
        if (calls.length >= 4) return http.Response('', 401);
        return http.Response('{}', 200);
      }),
    );

    api.onUnauthorized = ended.complete;
    final feed = TaskFeed(Conversations(api, 'r'))
      ..start()
      ..start();
    addTearDown(api.close);
    addTearDown(feed.dispose);
    feed.addListener(() {
      if (feed.connected && !live.isCompleted) live.complete();
    });
    await live.future.timeout(const Duration(seconds: 5));
    expect(calls, ['GET tasks', 'GET tasks', 'GET events']);
    await ended.future.timeout(const Duration(seconds: 5));
    await Future<void>.delayed(const Duration(milliseconds: 1100));
    expect(calls, ['GET tasks', 'GET tasks', 'GET events', 'GET tasks']);
    expect(readers, List.filled(4, 'r'));
    expect(feed.connected, isFalse);
  });
  for (final d in Display.values) {
    testWidgets('live step, text, stored answer and follow-up on ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final events = StreamController<List<int>>();
      final requests = <String>[];
      final opened = Completer<http.StreamedResponse>();
      http.StreamedResponse reply(Json data) => http.StreamedResponse(
        Stream.value(utf8.encode(jsonEncode(data))),
        200,
      );
      final api = Api(
        Uri.parse('https://reader.test'),
        isDisplay: d.couch,
        client: MockClient.streaming((request, _) async {
          requests.add(request.url.path);
          if (request.url.path.endsWith('/events')) {
            return http.StreamedResponse(events.stream, 200);
          }
          if (request.url.path.endsWith('/tasks')) {
            return reply({
              'running': [task],
            });
          }
          if (request.url.path.endsWith('/threads/ferry')) return opened.future;
          throw StateError('Unexpected path');
        }),
      );
      final remote = Conversations(api, 'reader');
      final feed = TaskFeed(remote)..start();
      final c = AskController(remote, feed: feed);
      final actions = <String>[];
      void emit(Json event) =>
          events.add(utf8.encode('${jsonEncode(event)}\n'));
      events.add(utf8.encode('bad frame\n{"type":"surprise"}\n'));
      emit({
        'type': 'snapshot',
        'tasks': [task],
      });
      await t.pump();
      unawaited(c.load('ferry'));
      await t.pump();
      emit({'type': 'message', 'message': question});
      emit({
        'type': 'thread',
        'thread': {...saved, 'liveTask': 'job'},
      });
      await t.pump();
      opened.complete(
        reply({
          'thread': saved,
          'messages': [question],
        }),
      );
      await t.pump();
      expect(c.messages, hasLength(1));
      expect(c.responding, isTrue);
      await t.pumpWidget(
        DisplayScope(
          d.couch,
          child: MaterialApp(
            home: Scaffold(
              body: ListenableBuilder(
                listenable: c,
                builder: (cxt, _) => Transcript(c, actions.add),
              ),
            ),
          ),
        ),
      );
      emit({
        'type': 'step',
        'id': 'job',
        'step': {'kind': 'reading', 'label': 'Reading the chapter', 'at': 1001},
      });
      emit({'type': 'text', 'id': 'job', 'delta': 'The boat '});
      emit({'type': 'text', 'id': 'job', 'delta': 'sailed'});
      await t.pump();
      await t.pump();
      expect(find.text('The boat sailed'), findsOneWidget);
      expect(find.textContaining('Reading the chapter'), findsOneWidget);
      emit({'type': 'message', 'message': answer});
      emit({'type': 'message', 'message': answer});
      emit({
        'type': 'message',
        'message': {...answer, 'id': 'foreign', 'thread': 'other'},
      });
      emit({
        'type': 'task',
        'task': {
          ...task,
          'summary': 'Read chapter 2',
          'status': 'done',
          'finishedAt': 4000,
        },
      });
      emit({'type': 'thread', 'thread': saved});
      await t.pumpAndSettle();
      expect(c.messages, hasLength(2));
      expect(find.text('The boat sailed away.'), findsOneWidget);
      expect(find.text('Ch. 2 · The boat'), findsOneWidget);
      expect(find.text('Read chapter 2 · 3 s'), findsOneWidget);
      expect(
        find.byTooltip('Copy answer'),
        d.couch ? findsNothing : findsOneWidget,
      );
      expect(find.text('Hidden fourth'), findsNothing);
      await click(t, 'Who sailed it?');
      expect(actions, ['Who sailed it?']);
      if (!d.couch) {
        await t.tap(find.byTooltip('Ask again'));
        expect(actions.last, 'Where is the boat?');
      }
      expect(requests.where((v) => v.endsWith('/events')).length, 1);
      expect(requests.every((v) => v.contains('/display/') == d.couch), isTrue);
      await t.pumpWidget(const SizedBox());
      c.dispose();
      feed.dispose();
      await events.close();
      await t.pump();
      expect(feed.state.tasks, isEmpty);
      api.close();
    });
  }
}
