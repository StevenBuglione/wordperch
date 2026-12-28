import 'dart:convert';
import 'dart:io';

import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/helpers.dart';
import 'package:wordperch_playground/reader/changes_elsewhere.dart';
import 'package:wordperch_playground/reader/connections/automations.dart';
import 'package:wordperch_playground/reader/helpers/list_page.dart';
import 'package:wordperch_playground/reader/helpers/on_home.dart';
import 'package:wordperch_playground/reader/helpers/page.dart';
import 'package:wordperch_playground/studio/sample_helpers.dart';

import 'support/helpers.dart';
import 'support/phone_tour.dart';

final _pictures = Platform.environment['PAGE_PICTURES'];
const _phone = Size(402, 874);

void _tour(
  String says,
  Future<void> Function(PhoneTour tour, SampleHelpers helpers) body, {
  Map<String, Object> replies = const {},
  double textScale = 1,
  String state = 'standard',
}) => testWidgets(says, (tester) async {
  deviceIn(tester, 'America/New_York');
  ChangesElsewhere.stopwatch = tester.binding.clock.stopwatch;
  addTearDown(() => ChangesElsewhere.stopwatch = Stopwatch.new);
  await PhoneTour.run(
    tester,
    screen: _phone,
    replies: replies,
    textScale: textScale,
    state: state,
    (tour) => body(tour, tour.library.helpers),
  );
});

Future<void> _list(PhoneTour tour) async {
  tour.start(openHelpers(tour.context, tour.session));
  await tour.settle();
}

Future<void> _back(PhoneTour tour) async {
  Navigator.pop(tour.context);
  await tour.settle();
}

List<String> _ofMe(Object? sent) => [
  for (final change in (sent! as Map)['changes'] as List)
    '${(change as Map)['place']}=${change['value']}',
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  _tour('an example is previewed, turned and kept', (tour, helpers) async {
    await _list(tour);
    await tour.tap('Sunday pick');
    expect(tour.labels, contains('Nothing happens until you keep it'));
    expect(
      find.text(
        'It can see your books and how far you are in them. It can’t change anything, and it doesn’t ask an AI.',
      ),
      findsOneWidget,
    );
    expect(helpers.home!['cards'], isEmpty);
    await tour.tap('How long an evening is: 3 hours');
    await tour.tap('5 hours');
    await tour.tap('Which collection: your books');
    await tour.tap('Rainy days, 6 books');
    expect(helpers.home!['cards'], isEmpty);
    await tour.tap('Keep');
    expect(find.byType(HelperPage), findsOneWidget);
    expect(tour.labels, contains('Which collection: Rainy days'));
    expect(tour.labels, contains('How long an evening is: 5 hours'));
    expect(helpers.home!['cards'], hasLength(1));
    await _back(tour);
    expect(find.byType(HelpersPage), findsOneWidget);
    expect(tour.labels, contains('More to try'));
  });

  _tour('a collection is asked for before it can be kept', (
    tour,
    helpers,
  ) async {
    await _list(tour);
    await tour.tap('Read in order');
    expect(tour.labels, contains('Which collection?'));
    expect(tour.labels, isNot(contains('Keep')));
    await tour.tap('Rainy days, 6 books');
    expect(tour.labels, contains('Which collection: Rainy days'));
    await tour.tap('Keep');
    expect(find.byType(HelperPage), findsOneWidget);
    await _back(tour);
    expect(tour.labels, contains('Read in order, When you finish a book'));
  });

  _tour('a new book it would have noticed is shown first', (
    tour,
    helpers,
  ) async {
    await _list(tour);
    await tour.tap('More by writers I like');
    expect(find.text('It would have found'), findsOneWidget);
    await tour.tap('Keep');
    expect(find.byType(HelperPage), findsOneWidget);
  });

  _tour('a finished book put in a collection is taken back', (
    tour,
    helpers,
  ) async {
    helpers.keep('keep-finished');
    await _list(tour);
    await tour.tapStarting('Keep what I finish');
    await tour.tap('Changes');
    await tour.tap('Take it back');
    expect(tour.labels, contains('Taken back'));
  });

  _tour('a diary is shown before it is kept, then opened and taken back', (
    tour,
    helpers,
  ) async {
    final opened = <String>[];
    tour.session.openNote = (_, id) => opened.add(id);
    await _list(tour);
    await tour.tap('Reading diary');
    expect(
      find.text('Your last few books would look like this'),
      findsOneWidget,
    );
    expect(find.textContaining('26 December 2026'), findsOneWidget);
    expect(find.textContaining('She counted the lamps'), findsNWidgets(2));
    await tour.tap('What goes with each book: the last line you highlighted');
    await tour.tap('no lines from it');
    expect(find.textContaining('She counted the lamps'), findsNothing);
    await tour.tap('Keep');
    expect(find.textContaining('14 December 2026'), findsNothing);
    expect(tour.labels, isNot(contains('Show it on the TV')));
    expect(find.bySemanticsLabel('On'), findsOneWidget);
    await tour.tap('Open Reading diary');
    expect(opened, ['sample-diary']);
    await tour.tap('Changes');
    await tour.tap('Take it back');
    expect(tour.labels, contains('Taken back'));
    await _back(tour);
    expect(find.textContaining('14 December 2026'), findsOneWidget);
  });

  _tour('a diary whose page is gone says why and can start a new one', (
    tour,
    helpers,
  ) async {
    helpers.deletePage(helpers.keep('reading-diary'));
    await _list(tour);
    await tour.tapStarting('Reading diary');
    expect(find.textContaining('Its page isn’t in your notes'), findsOneWidget);
    expect(tour.labels, isNot(contains('Open Reading diary')));
    await tour.tapStarting('On');
    expect(find.textContaining('Its page isn’t in your notes'), findsNothing);
    expect(tour.labels, contains('Open Reading diary'));
  });

  _tour(
    'what is sent elsewhere stands below the helpers and opens its page',
    (tour, helpers) async {
      helpers.keep('nearly-done');
      await _list(tour);
      expect(find.text('Sent elsewhere'), findsOneWidget);
      expect(
        tour.labels,
        containsAll([
          'When you highlight something, it goes to Readwise',
          'Your highlights, notes and finished books go to a folder on your server, Paused',
          'When you finish a book, it goes to Bird log, The last one didn’t arrive',
        ]),
      );
      await tour.tapStarting('When you highlight something');
      expect(find.byType(Automations), findsOneWidget);
      expect(tour.labels, contains('Automations'));
    },
    replies: {
      'me/automations': {
        'targets': [
          {
            'target': 'plugin',
            'label': 'Bird log',
            'plugin': 'bird',
            'hook': 'log',
            'events': ['book.finished'],
            'available': true,
          },
        ],
        'automations': [
          {
            'id': 'a',
            'label': 'Readwise',
            'target': 'readwise',
            'events': ['highlight.created'],
            'paused': false,
            'last': {'state': 'delivered', 'at': 1766000000},
          },
          {
            'id': 'b',
            'label': 'Reading',
            'target': 'markdown',
            'events': ['note.created', 'highlight.created', 'book.finished'],
            'paused': true,
          },
          {
            'id': 'c',
            'label': 'My log',
            'target': 'plugin',
            'plugin': 'bird',
            'hook': 'log',
            'events': ['book.finished'],
            'paused': false,
            'last': {'state': 'failed', 'at': 1766000000},
          },
        ],
      },
    },
  );

  _tour(
    'nothing is said about sending when nothing is sent',
    (tour, helpers) async {
      await _list(tour);
      expect(find.text('Sent elsewhere'), findsNothing);
    },
    replies: {
      'me/automations': {'targets': <Object>[], 'automations': <Object>[]},
    },
  );

  _tour('an open page shows what its helper picked meanwhile', (
    tour,
    helpers,
  ) async {
    final session = tour.session, id = helpers.keep('sunday-pick');
    await _list(tour);
    await tour.tapStarting('Sunday pick');
    final elsewhere = session.elsewhere..heard('boot-1-0');
    Future<String?> first() async =>
        (await session.helpers.page(id)).card.books.first.title;
    final before = (await first())!;
    expect(find.text(before), findsOneWidget);
    await session.api.call(
      Operation.pressHelper,
      path: {'id': id},
      body: {'operationId': HelperDesk.newOperation(), 'rule': 'pick'},
    );
    final after = (await first())!;
    expect(after, isNot(before));
    await tour.settle();
    expect(find.text(after), findsNothing);
    elsewhere.heard('boot-2-0');
    await tour.tester.pump(const Duration(seconds: 3));
    await tour.settle();
    expect(find.text(after), findsOneWidget);
    expect(find.byType(HelperPage), findsOneWidget);
  });

  _tour('a helper is pressed, taken back, paused and removed', (
    tour,
    helpers,
  ) async {
    final id = helpers.keep('sunday-pick');
    await _list(tour);
    await tour.tapStarting('Sunday pick');
    await tour.tap('Pick another');
    expect(tour.labels, contains('Sundays before'));
    await tour.tap('Changes');
    await tour.tap('Take it back');
    expect(tour.labels, contains('Taken back'));
    await _back(tour);
    await tour.tap('Remove');
    await tour.tap('Pause it instead');
    expect(tour.labels, contains('Paused'));
    await tour.tap('Remove');
    expect(tour.labels, isNot(contains('Pause it instead')));
    expect(find.byType(FilledButton).hitTestable(), findsNothing);
    await tour.tap('Cancel');
    expect(
      (helpers.reply('GET', 'me/helpers/$id', {})! as Map)['state'],
      'paused',
    );
    await tour.tap('Remove');
    await tour.tap('Remove');
    expect(find.byType(HelpersPage), findsOneWidget);
    expect(helpers.reply('GET', 'me/helpers/$id', {}), isNull);
  });

  _tour('a changed word can go back to how it was', (tour, helpers) async {
    helpers.keep('sunday-pick');
    await _list(tour);
    await tour.tapStarting('Sunday pick');
    await tour.tap('Which day: Sunday');
    expect(tour.labels, contains('Every day'));
    expect(tour.labels, isNot(contains('day')));
    await tour.tap('Friday');
    expect(tour.labels, contains('Which day: Friday'));
    expect(tour.labels, contains('Friday pick'));
    await tour.tap('Changes');
    await tour.tap('Use this again');
    await _back(tour);
    expect(tour.labels, contains('Which day: Sunday'));
  });

  _tour('a helper that lost its collection asks for another', (
    tour,
    helpers,
  ) async {
    helpers
      ..keep('sunday-pick')
      ..loses = true;
    await _list(tour);
    expect(tour.labels, contains('Which collection now?'));
    await tour.tapStarting('Sunday pick');
    expect(tour.labels, contains('Sunday pick is waiting for you'));
    expect(tour.labels, isNot(contains('Pick another')));
    helpers.loses = false;
    await tour.tap('Short and strange, 3 books');
    expect(tour.labels, contains('Which collection: Short and strange'));
    expect(tour.labels, contains('Pick another'));
  });

  _tour('the plus menu of a conversation leads to them', (tour, helpers) async {
    await tour.tap('Chats');
    await tour.tap('Add to your question');
    if (_pictures case final folder?) {
      await tour.photograph('$folder/plus-menu.png');
    }
    await tour.tap('Helpers');
    expect(find.byType(HelpersPage), findsOneWidget);
    expect(tour.labels, contains('Sunday pick'));
  });

  _tour('Home asks once and remembers the answer', (tour, helpers) async {
    helpers.offered = true;
    await tour.session.lookAgain();
    await tour.settle();
    final offer = find.byType(HelperOffer).evaluate().single.widget;
    final home = await tour.session.home;
    expect((offer as HelperOffer).book?.status, 'unread');
    expect(offer.book?.id, isNot(home.featured?.id));
    await tour.tap('No, thanks');
    expect(helpers.home!['offer'], false);
    await tour.session.lookAgain();
    await tour.settle();
    expect(tour.labels, isNot(contains('A short book every Sunday?')));
  });

  _tour('Home shows what a helper found and opens its page', (
    tour,
    helpers,
  ) async {
    helpers.keep('nearly-done');
    await tour.session.lookAgain();
    await tour.settle();
    expect(helpers.zones, ['America/New_York']);
    await tour.tap('Nearly done');
    expect(find.byType(HelperPage), findsOneWidget);
  });

  _tour('Settings leads to them', (tour, helpers) async {
    await tour.tap('Account');
    await tour.tapStarting('Helpers');
    expect(find.byType(HelpersPage), findsOneWidget);
  });

  _tour(
    'an account without helpers sees no way to them',
    (tour, _) async {
      await tour.tap('Account');
      expect(tour.labels, contains('Theme & text'));
      expect(tour.labels, isNot(contains('Helpers')));
    },
    replies: {
      'me': {
        'id': 'u',
        'name': 'Reader',
        'role': 'reader',
        'permissions': {'intelligence': true},
      },
    },
  );

  final sent = <Object?>[];
  _tour(
    'a preview that no longer holds is looked at again',
    (tour, _) async {
      await _list(tour);
      await tour.tap('Sunday pick');
      await tour.tap('Which day: Sunday');
      await tour.tap('Friday');
      await tour.tap('Keep');
      expect(find.byType(HelperPage), findsNothing);
      expect(tour.labels, contains('Keep'));
      expect(_ofMe(sent.single), ['day=friday']);
      expect((sent.single! as Map)['zone'], 'America/New_York');
    },
    replies: {
      'POST me/helpers': (http.BaseRequest request) {
        sent.add(jsonDecode((request as http.Request).body));
        return http.Response('{"code":"helper_changed"}', 409);
      },
    },
  );

  _tour('a message opens its helper and can pause it', (tour, helpers) async {
    await tour.visit(['inbox']);
    await tour.tap('Pause Sunday pick');
    expect(
      (helpers.reply('GET', 'me/helpers/sample-helper-1', {})! as Map)['state'],
      'paused',
    );
    expect(find.text('Sunday pick is paused'), findsOneWidget);
    expect(find.text('Pause Sunday pick'), findsNothing);
    await tour.tapStarting('Sunday pick');
    expect(find.byType(HelperPage), findsOneWidget);
  }, state: 'helped');

  _tour('the admin turns them off for everybody', (tour, helpers) async {
    await tour.visit(['admin', 'helpers']);
    await tour.tap('Readers can have helpers');
    expect(helpers.on, isFalse);
    expect(tour.labels, isNot(contains('Alex Reader')));
  }, state: 'owner');

  testWidgets('a sentence is read whole, then word by word', (tester) async {
    final handle = tester.ensureSemantics();
    deviceIn(tester, 'UTC');
    await PhoneTour.run(tester, screen: _phone, state: 'standard', (
      tour,
    ) async {
      await _list(tour);
      await tour.tap('Sunday pick');
      final sentence = tester.getSemantics(
        find.bySemanticsLabel(RegExp('^Every Sunday at')),
      );
      final words = <String>[];
      sentence.visitChildren((word) {
        words.add(word.label);
        expect(word.getSemanticsData().hasAction(SemanticsAction.tap), isTrue);
        return true;
      });
      expect(words, [
        'Which day: Sunday',
        'What time: 4 pm',
        'How many it picks: one',
        'Which collection: your books',
        'How long an evening is: 3 hours',
      ]);
    });
    handle.dispose();
  });

  for (final scale in [2.0, 3.1]) {
    _tour('the largest letters keep every page whole at $scale', (
      tour,
      helpers,
    ) async {
      for (final one in SampleHelpers.all) {
        helpers.keep(one);
      }
      await _list(tour);
      for (final name in [
        'Sunday pick',
        'A line',
        'Nearly done',
        'Read in order',
        'More by writers',
        'Keep what I finish',
      ]) {
        await tour.tapStarting(name);
        await tour.tap('Changes');
        await _back(tour);
        await tour.tap('Remove');
        await tour.tap('Cancel');
        await _back(tour);
      }
    }, textScale: scale);
  }
}
