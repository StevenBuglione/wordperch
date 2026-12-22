import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/calls.g.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show ModelOption;
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/study.dart';
import 'package:wordperch_playground/data/study_frames.dart';
import 'package:wordperch_playground/domain/ai_problems.dart';
import 'package:wordperch_playground/domain/reading_models.dart';

const source = {
  'chapter': 1,
  'href': 'a',
  'start': 10,
  'end': 29,
  'quote': 'Sana kept the lamp.',
};
const excerpt = {
  'mode': 'explain',
  'upTo': 1,
  'sources': [source],
};
const preview = {...excerpt, 'preparing': true};
const point = {
  'kind': 'Meaning',
  'sources': [0],
  'ai': true,
  'text': 'The lamp matters to Sana.',
};
const answer = {
  ...excerpt,
  'blocks': [point],
};
const input = {'mode': 'explain', 'noteId': 'abc'};
const route = {
  'operationId': 'first',
  'preparationId': 'prepare',
  'task': 'explain',
  'throughChapter': 1,
  'destination': 'source',
  'recipient': 'WordPerch',
  'billing': 'none',
  'comparisonAllowed': true,
  'cachedModel': {'id': 'local:one', 'label': 'One'},
};
const other = {
  'id': 'account:two',
  'label': 'Two',
  'service': 'OpenAI',
  'destination': 'openai',
  'billing': 'chatgpt-plan',
  'tasks': ['explain'],
};
final paid = {
  ...route,
  'compareTo': 'first',
  'comparisonAllowed': false,
  'recipient': 'OpenAI',
  'model': 'Two',
  'modelId': 'account:two',
  'billing': 'chatgpt-plan',
  'destination': 'openai',
  'preview': preview,
  'excerpts': 1,
  'confirmation': 'confirm',
};
Study fixture(
  Future<http.Response> Function(http.Request) send, {
  bool display = false,
}) => Study(
  Api(
    Uri.parse('http://localhost'),
    client: MockClient(send),
    isDisplay: display,
  ),
  'user',
  'book',
);
http.Response reply(Object data, [int status = 200]) =>
    http.Response.bytes(utf8.encode(jsonEncode(data)), status);
Json body(http.Request r) => jsonDecode(r.body) as Json;
String routeName(http.Request r) => r.url.pathSegments.last;
Matcher failure(String code) =>
    isA<ApiFailure>().having((e) => e.code, 'code', code);
void main() {
  test('only explicit study phrases become legacy study requests', () {
    expect(studyIntent('Who picked up the lamp?'), isNull);
    expect(studyIntent('Please quiz me on chapter 6'), {
      'mode': 'quiz',
      'chapter': 6,
      'count': 3,
    });
    expect(studyIntent('Give me a deep recap of what I read.'), {
      'mode': 'recap',
      'depth': 'deep',
    });
    expect(studyIntent('Resume my quiz.')?['resumeOnly'], true);
  });
  test(
    'the first final snapshot stops the read even inside a UTF-8 chunk',
    () async {
      final seen = <StudyPage>[];
      final line = jsonEncode({
        ...preview,
        'sources': [
          {...source, 'quote': 'Lùna 🎶'},
        ],
      });
      final body = StreamController<List<int>>();
      final payload = utf8.encode('\n$line\r\n${jsonEncode(answer)}\n');
      for (final byte in payload) {
        body.add([byte]);
      }
      body.add([0xff]);
      final page = await StudyFrames(seen.add).read(frames(body.stream));
      expect(seen.single.sources.single['quote'], 'Lùna 🎶');
      expect(page.generated, true);
      await body.close();
    },
  );
  test(
    'malformed and incomplete snapshots are distinct and never rendered',
    () async {
      final seen = <StudyPage>[];
      for (final bytes in [
        [0xff, 10],
        List.filled(256 * 1024 + 1, 32),
        utf8.encode('{"mode":"quiz","questions":[0]}\n'),
        utf8.encode('${jsonEncode({...preview, 'upTo': 0})}\n'),
      ]) {
        await expectLater(
          StudyFrames(seen.add).read(frames(Stream.value(bytes))),
          throwsA(failure('study_unchecked')),
        );
      }
      expect(seen, isEmpty);
      await expectLater(
        StudyFrames(null).read(frames(const Stream.empty())),
        throwsA(failure('incomplete_study')),
      );
    },
  );
  test(
    'fence, links, personal recap, detail and challenge coordinates are enforced',
    () {
      for (final invalid in [
        {...answer, 'chapter': 2},
        {...answer, 'from': 2},
        {...answer, 'person': 'Jon'},
        {...answer, 'sources': List.filled(33, source)},
        {
          ...answer,
          'blocks': [
            {...point, 'kind': 'Detail'},
          ],
        },
        {
          ...answer,
          'blocks': [
            {
              ...point,
              'sources': [1],
            },
          ],
        },
        {
          ...answer,
          'questions': [
            {
              'kind': 'Sequence',
              'prompt': 'Order',
              'source': 0,
              'why': '',
              'options': ['A', 'B'],
              'correct': [0],
            },
          ],
        },
      ]) {
        expect(
          () => StudyPage.read(invalid),
          throwsA(failure('study_unchecked')),
        );
      }
    },
  );
  test('trust checks run again for restored text and quiz evidence', () {
    bool safe(Json value) => checkedStudy(StudyPage.read(value));
    expect(safe(answer), true);
    for (final text in [
      'Sana kept the lamp.',
      'Too thin.',
      'As an AI I can help',
      'I saved it for you.',
      'She said “What a night!”',
      'This is a **guide** to light.',
      'Read it at www.test.invalid',
      'The first. The second. A third. The end.',
      'One\u200etwo three four five.',
    ]) {
      expect(
        safe({
          ...answer,
          'blocks': [
            {...point, 'text': text},
          ],
        }),
        false,
        reason: text,
      );
    }
    const quiz = {
      'kind': 'Cloze',
      'prompt': '“Sana kept the _____.”',
      'options': ['lamp', 'hat'],
      'source': 0,
      'correct': [0],
      'why': 'Read the line.',
    };
    expect(
      safe({
        ...excerpt,
        'mode': 'quiz',
        'questions': [quiz],
      }),
      true,
    );
    expect(
      safe({
        ...excerpt,
        'mode': 'quiz',
        'questions': [
          {
            ...quiz,
            'correct': [1],
          },
        ],
      }),
      false,
    );
    expect(
      safe({
        ...answer,
        'blocks': [point, point],
      }),
      false,
    );
  });
  test(
    'an incomplete run reconnects only to its own active operation on the display',
    () async {
      final calls = <String>[];
      late String id;
      final study = fixture((r) async {
        expect(r.url.path, startsWith('/api/v2/display/'));
        expect(r.headers.containsKey('X-WordPerch-Reader'), false);
        calls.add(routeName(r));
        if (routeName(r) == 'prepare') {
          id = body(r)['operationId'] as String;
          return reply({...route, 'operationId': id});
        }
        if (r.method == 'GET') {
          return reply({'operation': id, 'status': 'completed'});
        }
        expect(body(r), {'operationId': id, 'preparationId': 'prepare'});
        return calls.length == 2 ? http.Response('', 200) : reply(answer);
      }, display: true);
      expect((await study.start().read(input)).mode, 'explain');
      expect(calls, ['prepare', 'run', id, 'run']);
    },
  );
  test(
    'rejected preparations, expired operations and invalid frames never fall back',
    () async {
      for (final scenario in [
        'unexpected',
        'different',
        'gone',
        'invalid',
        'preview',
        'expired',
      ]) {
        final calls = <String>[];
        final study = fixture((r) async {
          calls.add(routeName(r));
          switch (routeName(r)) {
            case 'prepare':
              return reply({
                ...route,
                'operationId': body(r)['operationId'],
                if (scenario == 'unexpected') 'billing': 'chatgpt-plan',
                if (scenario == 'preview') 'preview': preview,
              });
            case 'cancel':
              return reply({});
            case 'run':
              if (scenario == 'invalid') {
                return reply({
                  'mode': 'quiz',
                  'sources': [false],
                });
              }
              if (scenario == 'expired') return reply({}, 404);
              return http.Response('', 200);
            default:
              return reply({
                'operation': scenario == 'different' ? 'stray' : routeName(r),
                'status': scenario == 'gone' ? 'cancelled' : 'completed',
              });
          }
        });
        await expectLater(
          study.start().read(input),
          throwsA(isA<ApiFailure>()),
        );
        expect(calls.last, 'cancel');
        expect(
          calls.where((c) => c == 'run').length,
          {'unexpected', 'preview'}.contains(scenario) ? 0 : 1,
        );
        expect(calls, isNot(contains('study')));
      }
    },
  );
  test('a connected account runs a study without another approval', () async {
    final calls = <String>[];
    final study = fixture((r) async {
      calls.add(routeName(r));
      if (routeName(r) == 'prepare') {
        return reply({
          ...paid,
          'operationId': body(r)['operationId'],
          'compareTo': null,
          'confirmation': null,
        });
      }
      return reply(answer);
    });
    final page = await study.start().read(input);
    expect(page.generated, true);
    expect(calls, ['prepare', 'run']);
  });
  test('an account plan is refused when it asks for confirmation', () async {
    final calls = <String>[];
    final study = fixture((r) async {
      calls.add(routeName(r));
      if (routeName(r) == 'cancel') return reply({});
      return reply({
        ...paid,
        'operationId': body(r)['operationId'],
        'compareTo': null,
      });
    });
    await expectLater(
      study.start().read(input),
      throwsA(failure('intelligence_confirmation_required')),
    );
    expect(calls, isNot(contains('run')));
  });
  test('a plan can be the default and answers every reading task', () {
    for (final (destination, billing) in [
      ('anthropic', 'claude-plan'),
      ('openai', 'chatgpt-plan'),
    ]) {
      final state = ModelSettings({
        'revision': 1,
        'settings': {'defaultModel': 'source'},
        'models': [
          {
            'id': 'account:plan',
            'label': 'Opus 5.5',
            'service': 'Plan',
            'destination': destination,
            'billing': billing,
            'status': 'ready',
            'tasks': readingTasks.keys.toList(),
          },
        ],
      });
      expect(state.models.single.asDefault, true);
      expect(state.defaultModel, 'auto');
      expect(state.effective?.label, 'Opus 5.5');
      expect(state.choices(null), ['auto', 'account:plan']);
      expect(state.choices('quiz'), contains('source'));
    }
  });
  test('provider failures have clear words', () {
    expect(aiProblem('claude_failed'), startsWith('Claude couldn’t finish'));
    expect(aiProblem('codex_signed_out'), startsWith('ChatGPT is signed out'));
    expect(aiProblem('claude_account'), contains('limit'));
    expect(aiProblem('book_not_found'), isNull);
  });
  test(
    'only old prepare routes permit a legacy request and never for resume or restore',
    () async {
      final calls = <String>[];
      final study = fixture((r) async {
        calls.add(routeName(r));
        return routeName(r) == 'study'
            ? reply(answer)
            : reply({'code': 'not_found'}, 404);
      });
      await study.start().read(input);
      await expectLater(
        study.start().read(studyIntent('Resume my quiz.')!),
        throwsA(isA<ApiFailure>()),
      );
      await expectLater(
        study.restore(StudyPlan(route)),
        throwsA(isA<ApiFailure>()),
      );
      await expectLater(
        study.start().read({...input, 'choice': 'passage-plan:foo'}),
        throwsA(failure('intelligence_confirmation_required')),
      );
      expect(calls, ['prepare', 'study', 'prepare', 'restore']);
    },
  );
  test(
    'a paid comparison never forwards the first answer or runs before confirmation',
    () async {
      for (final scenario in [
        'mismatch',
        'refuse',
        'consent',
        'stop',
        'changed',
      ]) {
        final calls = <String>[];
        var prompted = false;
        final study = fixture((r) async {
          calls.add(routeName(r));
          expect(r.body, isNot(contains('Sana')));
          if (routeName(r) == 'prepare') {
            expect(body(r)['compareTo'], 'first');
            return reply({
              ...paid,
              'operationId': body(r)['operationId'],
              if (scenario == 'mismatch')
                'preview': {
                  ...preview,
                  'sources': [
                    {...source, 'start': 11},
                  ],
                },
            });
          }
          if (routeName(r) == 'cancel') return reply({});
          expect(prompted, true);
          expect(
            body(r).keys,
            unorderedEquals(['confirmation', 'operationId', 'preparationId']),
          );
          expect(body(r)['confirmation'], 'confirm');
          return reply({
            ...answer,
            if (scenario == 'changed')
              'sources': [
                {...source, 'end': 25},
              ],
          });
        });
        final run = study.start();
        final result = run.compare(
          input,
          StudyPlan(route),
          StudyPage.read(answer),
          ReadingModel(ModelOption.fromJson(other)),
          confirm: (plan) async {
            expect(plan.paid, true);
            prompted = true;
            if (scenario == 'stop') await run.cancel();
            return scenario != 'refuse';
          },
        );
        if (scenario == 'consent') {
          expect((await result).generated, true);
        } else {
          await expectLater(result, throwsA(isA<ApiFailure>()));
        }
        expect(prompted, scenario != 'mismatch');
        expect(calls, [
          'prepare',
          if ({'changed', 'consent'}.contains(scenario)) 'run' else 'cancel',
        ]);
      }
    },
  );
}

Stream<wire.StudyPage> frames(Stream<List<int>> body) =>
    ApiCalls(
      Api(
        Uri.parse('https://reader.test'),
        client: MockClient.streaming(
          (_, _) async => http.StreamedResponse(body, 200),
        ),
      ),
    ).readerStudy(
      id: 'test',
      body: const wire.StudyRequest(mode: 'explain'),
      lineLimit: StudyFrames.lineLimit,
    );
