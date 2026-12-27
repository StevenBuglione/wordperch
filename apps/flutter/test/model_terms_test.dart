import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/chat_models.dart';
import 'package:wordperch_playground/reader/composer/model_picker.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

Map<String, Object?> _account(
  String id,
  String label,
  String cost,
  String privacy, {
  bool byUse = false,
}) => {
  'id': id,
  'provider': id,
  'label': label,
  'monogram': label[0],
  'costLine': cost,
  'privacyLine': privacy,
  'byUse': byUse,
  'models': [
    {'id': '$id-one', 'label': '$label One'},
    {'id': '$id-two', 'label': '$label Two'},
  ],
};

final _models = ChatModels(
  wire.AiModels.fromJson({
    'accounts': [
      _account(
        'claude',
        'Claude',
        "Uses your plan's limits",
        "Sent to Anthropic under your account's settings",
      ),
      _account(
        'openrouter',
        'OpenRouter',
        "Paid models use your key's credits",
        "Paid models keep nothing; free ones may keep what's sent",
        byUse: true,
      ),
    ],
    'defaults': <String, Object?>{},
    'favorites': <Object?>[],
    'recent': <Object?>[],
  }),
);

const _plan =
    "Claude. Uses your plan's limits. Sent to Anthropic under your account's "
    'settings.';
const _key =
    "Paid models use your key's credits. Paid models keep nothing; free ones "
    "may keep what's sent.";

String _sent(String company) =>
    'Sent to $company under your account’s settings.';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [
    Size(402, 874),
    Size(874, 402),
    Size(834, 1194),
    Size(1440, 900),
  ]) {
    testWidgets('one tap in the chat about a passage says who gets the words '
        'and who pays, ${screen.width} wide', (tester) async {
      await PhoneTour.run(tester, screen: screen, (tour) async {
        final book = await tour.session.catalog.book('test');
        await tour.show(ReadingPage(tour.session, book, null));
        await tour.settle(40);
        final page = tester.widget<PageBody>(find.byType(PageBody));
        final start = page.reader.text.indexOf('She had drawn');
        final end = page.reader.text.indexOf('\n', start);
        final quote = page.reader.text.substring(start, end);
        page.ask!(quote, true, (start: start, end: end));
        await tour.settle(40);
        await tour.tapStarting('Choose a model');
        await tour.settle();
        expect(
          tour.labels,
          containsAll([
            'Claude. Uses your Claude plan. ${_sent('Anthropic')}',
            'ChatGPT. Uses your ChatGPT plan. ${_sent('OpenAI')}',
          ]),
        );
      });
    });

    testWidgets('a key that pays by use says so at its model, before and '
        'after it is opened, ${screen.width} wide', (tester) async {
      await PhoneTour.run(tester, screen: screen, (tour) async {
        await tour.show(const SizedBox.expand(key: ValueKey('button')));
        final button = tester.element(find.byKey(const ValueKey('button')));
        tour.start(pickModel(button, _models, null));
        await tour.settle();
        expect(tour.labels, containsAll([_plan, 'OpenRouter. $_key']));
        expect(find.text('You pay for each answer'), findsOneWidget);
        await tour.tap('More from OpenRouter');
        await tour.settle();
        expect(tour.labels, containsAll(['OpenRouter', _key]));
        expect(tour.labels, isNot(contains(_plan)));
        expect(find.text('You pay for each answer'), findsNWidgets(2));
      });
    });
  }
}
