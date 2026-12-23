import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/domain/task_state.dart';
import 'package:wordperch_playground/domain/thinking.dart';
import 'package:wordperch_playground/domain/wire_values.dart';

Json step(String id, String label, String state, [String? result]) => {
  'type': 'tool_call',
  'callId': id,
  'tool': 'get_chapter',
  'label': label,
  'state': state,
  'result': ?result,
};

Json thought(String text, {String source = 'raw', int? seconds}) => {
  'type': 'reasoning',
  'text': text,
  'source': source,
  'seconds': ?seconds,
};

void main() {
  group('a saved answer', () {
    test('keeps the order the server saved', () {
      final thinking = Thinking.saved({
        'parts': [
          thought('First.', seconds: 9),
          step('a', 'Read chapter 1', 'done'),
          thought('Then.'),
          {'type': 'text', 'text': 'The answer.'},
        ],
      });
      expect(thinking.parts.map((part) => part.runtimeType), [
        Thought,
        ThinkingStep,
        Thought,
      ]);
      expect(thinking.seconds, 9);
      expect(thinking.state, ThinkingState.done);
    });

    test('has nothing to show when nothing was shared', () {
      final thinking = Thinking.saved({
        'parts': [
          thought('  '),
          {'type': 'text', 'text': 'The answer.'},
        ],
      });
      expect(thinking.empty, isTrue);
    });

    test('tells a stop from a failure', () {
      Thinking ended(String code) => Thinking.saved({
        'elapsedMs': 7400,
        'parts': [
          thought('First.', seconds: 3),
          {'type': 'problem', 'code': code, 'message': ''},
        ],
      });
      expect(ended('ai_task_stopped').state, ThinkingState.stopped);
      expect(ended('ai_task_stopped').seconds, 7);
      expect(ended('ai_provider_failed').state, ThinkingState.failed);
      expect(ended('ai_provider_failed').seconds, 3);
    });

    test('counts a chapter once and leaves out a closed one', () {
      final thinking = Thinking.saved({
        'parts': [
          step('a', 'Read chapter 1', 'done'),
          step('b', 'Read chapter 1', 'done'),
          step('c', 'Reading chapter 3', 'refused', 'No'),
        ],
      });
      expect(thinking.chapters, hasLength(1));
    });
  });

  group('the newest thought', () {
    String newest(String text) => Thought(text, summary: false).newest;
    test('waits for the end of a sentence', () {
      expect(newest('The map is'), '');
      expect(
        newest('The map is the first clue. And the'),
        'The map is the first clue.',
      );
    });
    test('takes a heading on its own', () {
      expect(newest('**Comparing the maps**'), 'Comparing the maps');
    });
  });

  group('the feed', () {
    late TaskState state;
    late int now;
    const running = {
      'id': 't',
      'kind': 'ask',
      'status': 'running',
      'title': 'Ask',
      'startedAt': 1,
      'steps': <Json>[],
    };
    setUp(() {
      now = 0;
      state = TaskState(now: () => now)
        ..apply({'type': 'snapshot', 'tasks': <Json>[]})
        ..apply({'type': 'task', 'task': running});
    });
    void reason(String words, [String source = 'raw']) => state.apply({
      'type': 'reasoning',
      'id': 't',
      'delta': words,
      'source': source,
    });
    void text(String words) =>
        state.apply({'type': 'text', 'id': 't', 'delta': words});

    test('joins words and updates a step in place', () {
      reason('The map ');
      reason('is wrong. ');
      state
        ..apply({
          'type': 'tool',
          'id': 't',
          'call': step('a', 'Reading chapter 1', 'running'),
        })
        ..apply({
          'type': 'tool',
          'id': 't',
          'call': step('a', 'Read chapter 1', 'done'),
        });
      final parts = state.thinking('t').parts;
      expect(parts, hasLength(2));
      expect((parts.first as Thought).text, 'The map is wrong. ');
      expect((parts.last as ThinkingStep).label, 'Read chapter 1');
      expect((parts.last as ThinkingStep).doing, 'Reading chapter 1');
    });

    test('times the thinking until the answer starts', () {
      reason('Hm. ');
      now = 9600;
      text('The book');
      now = 30000;
      expect(state.thinking('t').seconds, 10);
      expect(state.thinking('t').working, isFalse);
    });

    test('is empty from a server that sends none', () {
      expect(state.thinking('t').empty, isTrue);
      text('The book');
      expect(state.answer('t'), 'The book');
    });

    test('a gap never joins two halves of a sentence', () {
      reason('The map is ');
      text('The book ');
      state.apply({
        'type': 'snapshot',
        'tasks': [
          {
            ...running,
            'steps': [
              {'kind': 'writing', 'label': 'Writing'},
            ],
          },
        ],
      });
      reason('her mother.');
      text('end.');
      expect(state.answer('t'), 'The book ');
      expect(state.thinking('t').parts, hasLength(2));
      expect(state.thinking('t').seconds, isNull);
    });

    test('a question that had not been sent yet lost nothing', () {
      state.apply({
        'type': 'snapshot',
        'tasks': [running],
      });
      text('The book');
      expect(state.answer('t'), 'The book');
    });
  });

  group('what a server really sends', () {
    final recorded =
        jsonDecode(
              File(
                '../../tests/fixtures/intelligence/stream.json',
              ).readAsStringSync(),
            )
            as Json;
    final frames = {
      for (final frame in items(recorded, 'frames'))
        if (jsonDecode((frame['line'] as String).trim()) case final Json line
            when const {
              'step',
              'text',
              'reasoning',
              'tool',
            }.contains(line['type']))
          frame['name'] as String: line,
    };
    test('every line about the work is understood', () {
      for (final MapEntry(key: name, value: line) in frames.entries) {
        expect(() => AiTaskEvent.fromJson(line), returnsNormally, reason: name);
      }
    });
    test('a look without a state is still going on', () {
      final state = TaskState();
      void hears(String name) =>
          state.apply(AiTaskEvent.fromJson(frames[name]!).toJson());
      state.apply({
        'type': 'task',
        'task': {'id': 't1', 'status': 'running', 'startedAt': 1},
      });
      hears('reasoning, raw by default');
      hears('tool, smallest');
      final [thought as Thought, look as ThinkingStep] = state
          .thinking('t1')
          .parts;
      expect(thought.summary, isFalse);
      expect(look.running, isTrue);
      hears('tool, refused');
      expect(state.thinking('t1').steps.single.state, LookState.refused);
    });
  });

  group('the line', () {
    Thinking showing(List<ThinkingPart> parts) =>
        Thinking(parts, state: ThinkingState.working);
    final first = Thought('One.', summary: false);
    final second = Thought('One. Two two two two.', summary: false);
    test('holds each thing long enough to read', () {
      final pace = ThinkingPace();
      expect(pace.at(showing([first]), 0).words, 'One.');
      expect(pace.at(showing([second]), 400).words, 'One.');
      expect(pace.wait(400), 900);
      expect(pace.at(showing([second]), 1300).words, isNot('One.'));
      expect(pace.wait(1300), isNull);
    });
    test('goes back to Thinking after a finished step', () {
      final pace = ThinkingPace();
      final done = ThinkingStep.read(step('a', 'Read chapter 1', 'done'))!;
      expect(pace.at(showing([done]), 0).step, isNotNull);
      expect(pace.wait(0), ThinkingPace.lapse);
      expect(pace.at(showing([done]), 2600), ThinkingPace.nothing);
    });
  });
}
