import 'dart:convert';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/computer_links.dart';
import 'package:wordperch_playground/data/highlight_routes.dart';
import 'package:wordperch_playground/data/personal.dart';
import 'package:wordperch_playground/data/study.dart';
import 'package:wordperch_playground/domain/highlight_target.dart';
import 'reader_study_test.dart'
    show fixture, body, routeName, reply, source, preview, answer, point;

final practice = (id: 'practice:${'a' * 43}', label: 'Practice reader');
final sample = {'id': 'notes-sample:${'a' * 43}', 'label': 'Sample A'};
Json preparation(String operation) => {
  'operationId': operation,
  'preparationId': 'key',
  'task': 'explain',
  'throughChapter': 1,
  'destination': 'companion-practice',
  'recipient': 'My computer',
  'billing': 'none',
  'model': practice.label,
  'modelId': practice.id,
  'preview': preview,
  'excerpts': 1,
  'supportsSaving': true,
};

void main() {
  test('highlight menus reject malformed, mixed and ambiguous choices', () {
    final opts = [sample];
    expect(
      highlightChoices({'highlightChoices': opts}).single.label,
      'Sample A',
    );
    expect(
      highlightChoices({'highlightChoices': opts, 'bookPrivate': true}),
      isEmpty,
    );
    for (final menu in [
      [sample, sample],
      [
        sample,
        {...sample, 'id': 'notes-chatgpt:${'b' * 43}', 'label': 'B'},
      ],
      [
        sample,
        {...sample, 'id': 'notes-sample:${'c' * 43}'},
      ],
      [
        sample,
        {...sample, 'label': 'Other'},
      ],
      [
        {...sample, 'id': 'practice:${'a' * 43}'},
      ],
      [
        {...sample, 'id': 'notes-sample:short'},
      ],
      [
        {...sample, 'label': 'link://invalid'},
      ],
      [
        {...sample, 'label': '  Name'},
      ],
      [
        {...sample, 'label': 'Name\u202e'},
      ],
      List.generate(
        33,
        (i) => {
          'id': 'notes-sample:${i.toString().padLeft(43, 'a')}',
          'label': 'Choice $i',
        },
      ),
    ]) {
      expect(highlightChoices({'highlightChoices': menu}), isEmpty);
    }
  });
  test(
    'an altered confirmation cancels and never falls back or runs',
    () async {
      for (final change in <Json>[
        {'operationId': 'unrelated'},
        {'preparationId': ''},
        {'model': 'Another'},
        {'modelId': 'other'},
        {'billing': 'chatgpt-plan'},
        {'recipient': 'OpenAI'},
        {'includesNoteBody': true},
        {'excerpts': 2},
        {
          'needs': ['note'],
        },
        {'supportsSaving': false},
        {'cachedModel': <String, dynamic>{}},
        {'compareTo': 'other'},
        {'comparisonAllowed': true},
        {'throughChapter': 2},
        {'destination': 'local'},
        {
          'preview': {
            ...preview,
            'sources': [
              {...source, 'quote': 'An edited passage.'},
            ],
          },
        },
        {
          'preview': {
            ...preview,
            'blocks': [point],
          },
        },
      ]) {
        final calls = <String>[];
        final study = fixture((req) async {
          calls.add(routeName(req));
          if (routeName(req) == 'cancel') return reply({});
          final request = body(req);
          expect(
            request.keys,
            unorderedEquals(['mode', 'noteId', 'choice', 'operationId']),
          );
          return reply({
            ...preparation(request['operationId'] as String),
            ...change,
          });
        });
        await expectLater(
          study.start().highlight('note', source, practice),
          throwsA(isA<ApiFailure>()),
        );
        expect(calls, ['prepare', 'cancel']);
      }
    },
  );
  test(
    'a fixed sample cannot accept a different quote or a shared display',
    () async {
      for (final display in [true, false]) {
        final study = fixture(
          (_) async => fail('unexpected request'),
          display: display,
        );
        final option = (id: sample['id']!, label: sample['label']!);
        await expectLater(
          study.start().highlight('n', source, display ? practice : option),
          throwsA(isA<ApiFailure>()),
        );
      }
    },
  );
  test(
    'restoration verifies the answer source, copy threshold and separate evidence',
    () {
      final who = HighlightTarget.personal;
      final src = <String, dynamic>{
        ...source,
        'quote': 'Elin handed the blue atlas to Rowan before the ferry sailed.',
      };
      bool valid(String meaning, String detail) => who.verified(
        StudyPage.read({
          ...answer,
          'sources': [src],
          'blocks': [
            {...point, 'text': meaning},
            {...point, 'kind': 'Detail', 'text': detail},
          ],
        }),
        src,
        1,
      );
      expect(
        valid(
          'Elin passed the blue atlas to Rowan before the ferry sailed.',
          'the blue atlas to Rowan',
        ),
        isFalse,
      );
      expect(
        valid(
          'Elin passed the atlas to Rowan before the ferry sailed.',
          'the blue atlas to Rowan',
        ),
        isTrue,
      );
      expect(
        valid('Elin passed the atlas to Rowan before the ferry sailed.', 'the'),
        isFalse,
      );
      expect(who.verified(StudyPage.read(answer), src, 1), isFalse);
    },
  );
  test('a personal tab only exposes its existing named plan slots', () async {
    final calls = <int>[];
    final account = PersonalAccounts((path, data) async {
      expect(path, 'account');
      final slot = data['slot'] as int? ?? 0;
      calls.add(slot);
      return jsonEncode({
        'state': slot == 0 ? 'SIGNED_OUT' : 'PLAN',
        if (slot == 2) 'preferredModel': 'Birch',
      });
    }, passages: true);
    final study = Study(
      Api(
        Uri.parse('http://localhost'),
        client: MockClient((_) async => fail('unexpected network')),
        personal: account,
      ),
      'reader',
      'book',
    );
    const enabled = {'personalPassages': true};
    for (final config in [
      {...enabled, 'bookPrivate': true},
      {
        ...enabled,
        'highlightChoices': [<String, dynamic>{}],
      },
      <String, dynamic>{},
    ]) {
      expect(
        (await highlightRoutes(study, config, samplePassage)).accounts,
        isEmpty,
      );
    }
    expect((await highlightRoutes(study, enabled, 'short')).accounts, isEmpty);
    expect(calls, isEmpty);
    expect(
      (await highlightRoutes(study, enabled, samplePassage)).accounts.single,
      (slot: 2, title: 'Birch'),
    );
    expect(calls, [0, 1, 2]);
    await expectLater(
      account.passage('reader', 1, 'not-an-operation', PassageStep.start),
      throwsFormatException,
    );
  });
}
