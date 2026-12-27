import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/helpers.dart';
import 'package:wordperch_playground/domain/chat_answer.dart';
import 'package:wordperch_playground/domain/helper_suggestion.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/couch/answer.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/helpers/page.dart';
import 'package:wordperch_playground/reader/helpers/parts.dart';
import 'package:wordperch_playground/reader/helpers/suggested.dart';
import 'package:wordperch_playground/studio/chat_preview/answered.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';
import 'support/pictures.dart';

const _id = 'sample-helper-1';
const _keep = 'Keep this change';

Future<void> _suggested(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, HelperDesk helpers) body, {
  bool has = true,
  double textScale = 1,
  String language = 'en',
  Map<String, Object> replies = const {},
}) => PhoneTour.run(
  tester,
  (tour) async {
    if (has) tour.library.helpers.keep('sunday-pick');
    if (language != 'en') {
      StyleScope.of(tour.context)!.change((it) => it.setLanguage(language));
      await tour.settle();
    }
    await tour.tap('Chats');
    final desk = tester.widget<ChatStage>(find.byType(ChatStage)).rooms.desk;
    await tour.settle();
    unawaited(desk.open('helper'));
    await tour.settle(20);
    await tester.ensureVisible(find.byType(SuggestedChange));
    await tour.settle();
    await body(tour, desk.session.helpers);
  },
  screen: const Size(402, 874),
  textScale: textScale,
  novel: SampleNovel(),
  replies: replies,
  chats: ChatPreviewState()..answered = true,
);

Finder _says(String words) => find.textContaining(words, findRichText: true);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a suggested change is kept with one tap', (tester) async {
    await _suggested(tester, (tour, helpers) async {
      expect(find.text('Now'), findsOneWidget);
      expect(_says('Every Sunday at 4 pm'), findsOneWidget);
      expect(_says('Every Saturday at 4 pm'), findsOneWidget);
      final before = await helpers.page(_id);
      expect(before.name_, 'Sunday pick');
      await takePicture(tester, 'helper-change');
      await tour.tap(_keep);
      expect(find.text('Kept. Next: Saturday at 4 pm'), findsOneWidget);
      await takePicture(tester, 'helper-change-kept');
      expect(find.text(_keep), findsNothing);
      expect(_says('Every Sunday at 4 pm'), findsNothing);
      final after = await helpers.page(_id);
      expect(after.fingerprint, isNot(before.fingerprint));
      await tour.tap('Open Saturday pick');
      expect(find.byType(HelperPage), findsOneWidget);
    });
  });

  testWidgets('a helper changed since can’t be kept from an old card', (
    tester,
  ) async {
    await _suggested(tester, (tour, helpers) async {
      await helpers.change(
        _id,
        const HelperEdit(
          changes: [HelperChange(place: 'choices.evening', value: '300')],
        ),
      );
      await tour.settle();
      expect(find.text(_keep), findsNothing);
      expect(_says('This helper has changed since.'), findsOneWidget);
      await takePicture(tester, 'helper-change-moved');
    });
  });

  testWidgets('a helper that is gone offers nothing to keep', (tester) async {
    await _suggested(tester, has: false, (tour, helpers) async {
      expect(find.text(_keep), findsNothing);
      expect(find.text('You no longer have this helper.'), findsOneWidget);
    });
  });

  testWidgets('a change that doesn’t arrive can be kept again', (tester) async {
    var refused = true;
    final sent = <Object?>[];
    await _suggested(
      tester,
      replies: {
        'PATCH me/helpers/$_id': (http.BaseRequest request) {
          sent.add(jsonDecode((request as http.Request).body));
          if (!refused) return null;
          return http.Response('{"code":"helper_failed"}', 503);
        },
      },
      (tour, helpers) async {
        await tour.tap(_keep);
        expect(find.text(_keep), findsOneWidget);
        refused = false;
        await tour.settle(200);
        await tour.tap(_keep);
        expect(find.text('Kept. Next: Saturday at 4 pm'), findsOneWidget);
        expect(sent, hasLength(2));
        final data = suggestedSaturday['data'] as Json;
        expect(sent.last, {
          for (final part in ['changes', 'from', 'to']) part: data[part],
        });
      },
    );
  });

  testWidgets('a keyboard reaches Keep and the helper', (tester) async {
    await _suggested(tester, (tour, helpers) async {
      final keep = find.widgetWithText(HelperButton, _keep);
      var reached = false;
      for (var i = 0; i < 60 && !reached; i++) {
        await tester.sendKeyEvent(LogicalKeyboardKey.tab);
        await tour.settle(2);
        final on = FocusManager.instance.primaryFocus?.context;
        reached =
            on != null &&
            find
                .descendant(of: keep, matching: find.byWidget(on.widget))
                .evaluate()
                .isNotEmpty;
      }
      expect(reached, isTrue);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tour.settle();
      expect(find.text('Kept. Next: Saturday at 4 pm'), findsOneWidget);
    });
  });

  for (final (language, now, then) in [
    ('en', 'Now', 'With this change'),
    ('es', 'Ahora', 'Con este cambio'),
  ]) {
    testWidgets('$language: both sentences are heard, at any size', (
      tester,
    ) async {
      final spoken = tester.ensureSemantics();
      for (final scale in [1.0, 2.0, 3.1]) {
        await _suggested(tester, textScale: scale, language: language, (
          tour,
          helpers,
        ) async {
          expect(tester.takeException(), isNull, reason: '$scale');
          await takePicture(tester, 'helper-change-$language-$scale');
          for (final (label, day) in [(now, 'Sunday'), (then, 'Saturday')]) {
            expect(
              find.bySemanticsLabel(
                '$label: Every $day at 4 pm it picks one short book.',
              ),
              findsOneWidget,
              reason: '$scale',
            );
          }
        });
        await tester.pumpWidget(const SizedBox());
      }
      spoken.dispose();
    });
  }

  testWidgets('the TV shows the change and leaves keeping it to the phone', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      tv: true,
      screen: const Size(1920, 1080),
      edges: FakeViewPadding.zero,
      (tour) async {
        await tour.show(
          Material(
            child: CouchAnswer(
              tour.session,
              {
                'role': 'assistant',
                'parts': [
                  {'type': 'text', 'text': 'It can.'},
                  suggestedSaturday,
                ],
              },
              null,
              open: (_) => null,
            ),
          ),
        );
        expect(tester.takeException(), isNull);
        expect(find.text('Changes are kept on your phone.'), findsOneWidget);
        await takePicture(tester, 'helper-change-tv');
        expect(find.text(_keep), findsNothing);
        final small = <double>[];
        void measure(InlineSpan span, double size) {
          final own = span.style?.fontSize ?? size;
          if (span case TextSpan(:final text?) when text.trim().isNotEmpty) {
            if (own < 24) small.add(own);
          }
          if (span case TextSpan(:final children?)) {
            for (final child in children) {
              measure(child, own);
            }
          }
        }

        for (final words in tester.widgetList<RichText>(
          find.descendant(
            of: find.byType(CouchSuggested),
            matching: find.byType(RichText),
          ),
        )) {
          measure(words.text, 0);
        }
        expect(small, isEmpty);
      },
    );
  });

  test('a card that isn’t whole is left out', () {
    expect(HelperSuggestion.read(suggestedSaturday), isNotNull);
    for (final part in ['helper', 'from', 'to', 'now', 'then', 'changes']) {
      final data = {...suggestedSaturday['data'] as Json}..remove(part);
      expect(
        HelperSuggestion.read({...suggestedSaturday, 'data': data}),
        isNull,
        reason: part,
      );
    }
    for (final MapEntry(key: part, value: broken) in {
      'now': [<dynamic>[]],
      'then': [
        {'text': 'Every Saturday at 4 pm it picks one short book.'},
      ],
      'changes': [
        {'place': 'day', 'value': 'saturday'},
        {'place': 'time'},
      ],
    }.entries) {
      for (final value in [const <dynamic>[], broken]) {
        final data = {...suggestedSaturday['data'] as Json, part: value};
        expect(
          HelperSuggestion.read({...suggestedSaturday, 'data': data}),
          isNull,
          reason: '$part: $value',
        );
      }
    }
    expect(
      copiedText({
        'parts': [suggestedSaturday],
      }),
      startsWith('“Sunday pick”. Now:'),
    );
  });
}
