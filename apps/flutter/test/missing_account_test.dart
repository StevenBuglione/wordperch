import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/reading_models.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/intelligence/connect_here.dart';
import 'package:wordperch_playground/reader/intelligence/model_controls.dart';
import 'package:wordperch_playground/reader/notebook/whole_making.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';
import 'support/reader_key.dart' show said;

const _phone = Size(402, 874), _tv = Size(1920, 1080);
const _gone = 'Claude isn’t connected any more. Nothing was sent.';
const _unnamed =
    'The AI account you chose isn’t connected any more. Nothing was sent.';

class _Preferences {
  _Preferences(this.settings, {this.claude = 'needs_sign_in'});
  Json settings;
  final String claude;
  int saved = 0;

  Json _account(String id, String label, String status) => {
    'id': 'account:$id',
    'label': label,
    'service': label,
    'destination': id == 'claude' ? 'anthropic' : 'openai',
    'billing': id == 'claude' ? 'claude-plan' : 'chatgpt-plan',
    'status': status,
    'tasks': readingTasks.keys.toList(),
  };

  Json get _state => {
    'revision': saved + 1,
    'bookPrivate': false,
    'settings': settings,
    'models': [
      _account('claude', 'Claude', claude),
      _account('codex', 'ChatGPT', 'ready'),
    ],
  };

  http.Response _save(http.BaseRequest request) {
    final sent = jsonDecode((request as http.Request).body) as Json;
    settings = sent['settings'] as Json;
    saved++;
    return said(_state);
  }

  Map<String, Object> get replies => {
    'GET me/intelligence': (http.BaseRequest _) => said(_state),
    'PATCH me/intelligence': _save,
    'GET display/intelligence': (http.BaseRequest _) => said(_state),
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> asks(
    WidgetTester tester,
    _Preferences kept,
    Future<void> Function(PhoneTour tour, List<bool> again) then, {
    bool tv = false,
  }) => PhoneTour.run(
    tester,
    screen: tv ? _tv : _phone,
    tv: tv,
    replies: kept.replies,
    (tour) async {
      final again = <bool>[];
      await tour.show(
        Material(
          child: NeedsAccount(
            tour.session,
            'From the book’s own words.',
            task: 'word',
            connected: () => again.add(true),
          ),
        ),
      );
      await tour.settle(10);
      await then(tour, again);
    },
  );

  testWidgets(
    'a picked account that is gone is named, and nothing replaces it',
    (tester) async {
      final kept = _Preferences({'defaultModel': 'account:claude'});
      await asks(tester, kept, (tour, again) async {
        expect(tour.labels.join('\n'), contains(_gone));
        expect(tour.labels, containsAllInOrder(['Choose another', 'Reset']));
        expect(tour.labels, isNot(contains('Connect an AI account')));
        expect(kept.saved, 0);
        expect(again, isEmpty);
      });
    },
  );

  testWidgets('reset goes back to automatic and asks again', (tester) async {
    final kept = _Preferences({'defaultModel': 'account:claude'});
    await asks(tester, kept, (tour, again) async {
      await tour.tap('Reset');
      await tour.settle(10);
      expect(kept.settings['defaultModel'] ?? 'auto', 'auto');
      expect(again, [true]);
    });
  });

  testWidgets('reset of one feature leaves the default alone', (tester) async {
    final kept = _Preferences({
      'defaultModel': 'account:codex',
      'tasks': {'word': 'account:claude'},
    });
    await asks(tester, kept, (tour, again) async {
      expect(tour.labels.join('\n'), contains(_gone));
      await tour.tap('Reset');
      await tour.settle(10);
      expect(kept.settings['defaultModel'], 'account:codex');
      expect(kept.settings['tasks'] ?? const <String, Object>{}, isEmpty);
      expect(again, [true]);
    });
  });

  testWidgets('an account that is only starting is not called missing', (
    tester,
  ) async {
    final kept = _Preferences({
      'defaultModel': 'account:claude',
    }, claude: 'offline');
    await asks(tester, kept, (tour, _) async {
      expect(tour.labels.join('\n'), isNot(contains('isn’t connected')));
    });
  });

  testWidgets('a TV says the same and sends the reader to the phone', (
    tester,
  ) async {
    final kept = _Preferences({'defaultModel': 'account:claude'});
    await asks(tester, kept, tv: true, (tour, _) async {
      final words = tour.labels.join('\n');
      expect(words, contains('$_gone Choose another one on your phone.'));
      expect(tour.labels, isNot(contains('Choose another')));
      expect(tour.labels, isNot(contains('Reset')));
    });
  });

  testWidgets('one page for a book says that the picked account is gone', (
    tester,
  ) async {
    final kept = _Preferences({'defaultModel': 'account:claude'});
    await PhoneTour.run(
      tester,
      screen: _phone,
      replies: {
        ...kept.replies,
        'POST me/notebook/books/test/one-page': () =>
            said({'code': 'intelligence_account_required'}, 409),
      },
      (tour) async {
        final making = WholeMaking(tour.session, 'test');
        addTearDown(making.dispose);
        expect(await making.make(), isFalse);
        tellUnmade(tour.context, making, 'It wasn’t made');
        await tour.settle();
        expect(tour.labels, contains(_unnamed));
        await tour.tap('Choose another');
        await tour.settle(10);
        expect(tour.labels.join('\n'), contains(_gone));
      },
    );
  });

  Json chatAccount(String id, String label, [String? hint]) => {
    'id': 'account:$id',
    'label': label,
    'provider': id,
    'monogram': label[0],
    'costLine': '',
    'privacyLine': '',
    'models': [
      {
        'id': '$id-model',
        'label': '$label model',
        'description': '',
        'reasoning': true,
        'tools': true,
        'vision': true,
        'hint': ?hint,
      },
    ],
  };

  for (final (what, claude) in [
    ('is signed out', chatAccount('claude', 'Claude', 'Sign in again')),
    ('was removed', null),
  ]) {
    testWidgets('a chat whose picked account $what sends nothing and says so', (
      tester,
    ) async {
      final kept = _Preferences({'defaultModel': 'account:claude'});
      await PhoneTour.run(
        tester,
        screen: _phone,
        replies: {
          ...kept.replies,
          'GET me/ai/models': {
            'accounts': [?claude, chatAccount('codex', 'ChatGPT')],
            'defaults': {
              'ask': {'account': 'account:claude'},
            },
            'favorites': <Object>[],
            'recent': <Object>[],
          },
        },
        (tour) async {
          await tour.tap('Chats');
          final desk = tester
              .state<ChatStageState>(find.byType(ChatStage))
              .rooms
              .desk;
          desk
            ..fresh()
            ..write('Who keeps the lamp?');
          await tour.settle(10);
          unawaited(desk.send());
          await tour.settle(20);
          expect(tour.labels.join('\n'), contains(_gone));
          expect(tour.labels, contains('Choose another'));
          expect(tour.labels, isNot(contains('Reset')));
          expect(desk.draft.text, 'Who keeps the lamp?');
          await tour.tap('Choose another');
          await tour.settle(20);
          expect(tour.labels.join('\n'), contains('ChatGPT'));
        },
      );
    });
  }

  for (final screen in [_phone, const Size(1440, 900)]) {
    testWidgets(
      'the keys alone choose another account and lead back to the draft, ${screen.width} wide',
      (tester) async {
        final kept = _Preferences({'defaultModel': 'account:claude'});
        await PhoneTour.run(
          tester,
          screen: screen,
          replies: {
            ...kept.replies,
            'GET me/ai/models': {
              'accounts': [
                chatAccount('claude', 'Claude', 'Sign in again'),
                chatAccount('codex', 'ChatGPT'),
              ],
              'defaults': {
                'ask': {'account': 'account:claude'},
              },
              'favorites': <Object>[],
              'recent': <Object>[],
            },
          },
          (tour) async {
            await tour.tap('Chats');
            final desk = tester
                .state<ChatStageState>(find.byType(ChatStage))
                .rooms
                .desk;
            desk
              ..fresh()
              ..write('Who keeps the lamp?');
            await tour.settle(10);
            Future<void> key(LogicalKeyboardKey key) async {
              await tester.sendKeyEvent(key);
              await tour.settle(20);
            }

            Future<void> meetsTheNotice() async {
              desk.focus.requestFocus();
              unawaited(desk.send());
              await tour.settle(20);
              expect(tour.labels.join('\n'), contains(_gone));
            }

            Future<void> opensThePicker() async {
              await key(LogicalKeyboardKey.tab);
              final reached = FocusManager.instance.primaryFocus!.context!
                  .findAncestorWidgetOfExactType<Press>();
              expect(reached?.name, 'Choose another');
              await key(LogicalKeyboardKey.enter);
              expect(tour.labels, contains('ChatGPT model'));
            }

            void isBackAtTheDraft(String model) {
              expect(tour.labels.join('\n'), isNot(contains(_gone)));
              expect(desk.draft.text, 'Who keeps the lamp?');
              expect(desk.focus.hasPrimaryFocus, isTrue);
              expect(desk.chat.selected?.label, model);
            }

            await meetsTheNotice();
            await key(LogicalKeyboardKey.escape);
            isBackAtTheDraft('Claude model');

            await meetsTheNotice();
            await opensThePicker();
            await key(LogicalKeyboardKey.escape);
            isBackAtTheDraft('Claude model');

            await meetsTheNotice();
            await opensThePicker();
            await key(LogicalKeyboardKey.tab);
            await key(LogicalKeyboardKey.enter);
            isBackAtTheDraft('ChatGPT model');
          },
        );
      },
    );
  }

  testWidgets('a finger that closes the notice brings no keyboard up', (
    tester,
  ) async {
    final kept = _Preferences({'defaultModel': 'account:claude'});
    await PhoneTour.run(
      tester,
      screen: _phone,
      replies: {
        ...kept.replies,
        'GET me/ai/models': {
          'accounts': [chatAccount('codex', 'ChatGPT')],
          'defaults': {
            'ask': {'account': 'account:claude'},
          },
          'favorites': <Object>[],
          'recent': <Object>[],
        },
      },
      (tour) async {
        await tour.tap('Chats');
        final desk = tester
            .state<ChatStageState>(find.byType(ChatStage))
            .rooms
            .desk;
        desk
          ..fresh()
          ..write('Who keeps the lamp?');
        await tour.settle(10);
        unawaited(desk.send());
        await tour.settle(20);
        await tester.tapAt(const Offset(200, 20));
        await tour.settle(20);
        expect(tour.labels.join('\n'), isNot(contains(_gone)));
        expect(desk.focus.hasFocus, isFalse);
      },
    );
  });

  for (final screen in [_phone, const Size(1440, 900)]) {
    testWidgets(
      'each feature says what answers and why, ${screen.width} wide',
      (tester) async {
        final kept = _Preferences({
          'defaultModel': 'account:codex',
          'tasks': {'quiz': 'account:claude', 'recap': 'account:codex'},
        });
        await PhoneTour.run(tester, screen: screen, replies: kept.replies, (
          tour,
        ) async {
          await tour.show(
            Material(
              child: SingleChildScrollView(
                child: ModelControls(
                  ReadingModels(tour.session.api, tour.session.reader.id),
                  byFeature: true,
                  overview: false,
                ),
              ),
            ),
          );
          await tour.settle(10);
          final words = tour.labels.join('\n');
          expect(words, contains('Not connected any more'));
          expect(words, contains('You chose it for this'));
          expect(words, contains('Your default'));
          await tour.tap('Reset');
          await tour.settle(10);
          expect(kept.settings['tasks'] ?? const <String, Object>{}, isEmpty);
          expect(kept.settings['defaultModel'], 'account:codex');
          expect(
            tour.labels.join('\n'),
            isNot(contains('Not connected any more')),
          );
        });
      },
    );
  }
}
