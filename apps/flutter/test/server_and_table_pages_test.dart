import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/devices.dart';
import 'package:wordperch_playground/reader/chat/answer_text.dart';
import 'package:wordperch_playground/reader/pairing.dart';
import 'package:wordperch_playground/reader/settings/fresh.dart';

import 'support/phone_tour.dart';

const phone = Size(393, 852);
const largestAppleText = 3.12;

const wideTable = '''
| Who | Role | First seen | What they want |
| --- | --- | --- | --- |
| Mara Quill | Keeper of the lamp | Chapter 1 | To find the lantern |
| Jory Vale | Ferry bell ringer | Chapter 2 | To cross before dark |
''';

Future<List<String>> _signedIn(PhoneTour tour) async => [
  for (final device in (await Devices(tour.api).mine()).devices) device.id,
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a device not used lately can be removed', (tester) async {
    await PhoneTour.run(tester, screen: phone, (tour) async {
      await tour.prefer(DevicesPage(tour.session));
      await tour.tapStarting('Not used lately');
      await tour.tap('Firefox on Windows');
      await tour.tap('Sign out');
      expect(await _signedIn(tour), contains('old-laptop'));
      await tester.tap(find.text('Sign out').last);
      await tour.settle();
      expect(await _signedIn(tour), isNot(contains('old-laptop')));
      expect(await _signedIn(tour), containsAll(['here', 'laptop']));
      expect(find.text('Firefox on Windows'), findsNothing);
    });
  });

  testWidgets('the open inbox shows a new book by itself', (tester) async {
    final waiting = <Map<String, Object>>[];
    var asked = 0;
    http.Response inbox() {
      asked++;
      return http.Response(
        jsonEncode(waiting),
        200,
        headers: {'content-type': 'application/json'},
      );
    }

    await PhoneTour.run(
      tester,
      screen: phone,
      replies: {
        'GET admin/libraries': {
          'kinds': <Object>[],
          'libraries': [
            {
              'id': 'shelf',
              'name': 'Shelf',
              'kind': 'managed',
              'state': 'connected',
              'first': false,
              'location': 'Books',
            },
          ],
        },
        'GET admin/libraries/inbox': inbox,
      },
      (tour) async {
        await tour.visit(const ['admin', 'libraries']);
        await tester.pump(FreshScope.pause);
        await tour.settle();
        expect(asked, 0, reason: 'a closed inbox asks for nothing');
        await tour.tap('Review inbox');
        expect(find.text('Your inbox is empty.'), findsOneWidget);
        expect(find.byTooltip('Refresh inbox'), findsNothing);
        waiting.add({'name': 'Lantern.epub', 'bytes': 2048, 'stamp': 'a'});
        await tester.pump(FreshScope.pause);
        await tour.settle();
        expect(find.text('Lantern.epub'), findsOneWidget);

        Future<int> whileAway(Future<void> Function() leave) async {
          await leave();
          final before = asked;
          await tester.pump(FreshScope.pause * 4);
          await tour.settle();
          return asked - before;
        }

        void turn(List<AppLifecycleState> states) =>
            states.forEach(tester.binding.handleAppLifecycleStateChanged);
        expect(
          await whileAway(() async {
            turn(const [AppLifecycleState.inactive, AppLifecycleState.hidden]);
          }),
          0,
          reason: 'an app in the background asks for nothing',
        );
        turn(const [AppLifecycleState.inactive, AppLifecycleState.resumed]);
        await tour.settle();
        final open = asked;
        await tester.pump(FreshScope.pause);
        await tour.settle();
        expect(asked, greaterThan(open), reason: 'back in view it goes on');
        await tour.tap('Close inbox');
        expect(await whileAway(() async {}), 0, reason: 'closed again');
        await tour.tap('Review inbox');
        expect(
          await whileAway(() => tour.tap('Back')),
          0,
          reason: 'a page that is closed asks for nothing',
        );
      },
    );
  });

  for (final scale in [1.0, 2.0, largestAppleText]) {
    testWidgets('a reshaped table is whole at $scale times the text size', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: phone, textScale: scale, (
        tour,
      ) async {
        await tour.show(
          const Scaffold(
            body: SingleChildScrollView(
              padding: EdgeInsets.all(20),
              child: AnswerText(wideTable, 17),
            ),
          ),
        );
        final answer = find.byType(AnswerText);
        expect(
          find.descendant(of: answer, matching: find.byType(Table)),
          findsNothing,
        );
        final lines = tester
            .renderObjectList<RenderParagraph>(
              find.descendant(of: answer, matching: find.byType(RichText)),
            )
            .toList();
        final said = lines.map((line) => line.text.toPlainText()).join('\n');
        for (final word in [
          'Mara Quill',
          'Keeper of the lamp',
          'To find the lantern',
          'Jory Vale',
          'First seen',
          'To cross before dark',
        ]) {
          expect(said, contains(word));
        }
        for (final line in lines) {
          final text = line.text.toPlainText();
          final words = line.getMinIntrinsicWidth(double.infinity);
          expect(
            words,
            lessThanOrEqualTo(line.constraints.maxWidth + .5),
            reason: 'a word is broken or cut in “$text”',
          );
          expect(line.didExceedMaxLines, isFalse, reason: text);
          expect(line.textScaler.scale(10), closeTo(10 * scale, .01));
        }
        expect(tester.takeException(), isNull);
      });
    });
  }
}
