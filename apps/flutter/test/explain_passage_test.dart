import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/ai_accounts.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/chat_answer.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/intelligence/sign_in.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_accounts.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874), _computer = Size(1440, 900);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [_phone, _computer]) {
    for (final account in sampleAccounts) {
      testWidgets(
        '${account['label']} says what it gets and who pays before anything is '
        'sent, ${screen.width} wide',
        (tester) async {
          await PhoneTour.run(tester, screen: screen, (tour) async {
            final session = tour.session;
            tour.start(
              connectAccount(
                tour.context,
                AiAccounts(session.api, session.reader.id),
                AiAccount(
                  wire.AiConnection.fromJson({
                    ...account,
                    'state': 'signed_out',
                  }),
                ),
                session.reader.name,
              ),
            );
            await tour.settle();
            final said = tour.labels.join('\n');
            expect(said, contains('What it receives'));
            expect(said, contains(account['dataHandling']));
            expect(said, contains('Who pays'));
            expect(said, contains(account['cost']));
            await tour.tap('Close');
            await tour.settle(40);
          });
        },
      );
    }

    testWidgets('Explain leaves from the picked words and comes back to them, '
        '${screen.width} wide', (tester) async {
      await PhoneTour.run(tester, screen: screen, (tour) async {
        final book = await tour.session.catalog.book('test');
        await tour.show(ReadingPage(tour.session, book, null));
        await tour.settle(40);
        final page = tester.widget<PageBody>(find.byType(PageBody));
        final reader = page.reader;
        final start = reader.text.indexOf('She had drawn');
        final end = reader.text.indexOf('\n', start);
        final quote = reader.text.substring(start, end);
        final place = (reader.href, reader.offset);
        page.ask!(quote, true, (start: start, end: end));
        await tour.settle(20);
        final chat = tester
            .widget<ChatRoute>(find.byType(ChatRoute))
            .hub!
            .desk
            .chat;
        final asked = chat.messages
            .where((m) => m['role'] == 'reader' && m['context'] != null)
            .toList();
        expect(asked, hasLength(1));
        expect(bodyText(asked.single), 'Explain this in plain words.');
        expect(asked.single['context'], [
          containsPair('book', 'test'),
          allOf(
            containsPair('kind', 'selection'),
            containsPair('book', 'test'),
            isNot(contains('upToChapter')),
            containsPair('quote', quote),
          ),
        ]);
        expect(chat.selected?.id.account, 'claude');
        await tour.tap(screen == _phone ? 'Back' : 'Close');
        await tour.settle();
        expect(find.byType(ChatRoute), findsNothing);
        expect((reader.href, reader.offset), place);
        expect(reader.playing, isFalse);
      });
    });
  }
}
