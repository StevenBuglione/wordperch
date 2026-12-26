import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/guest/guest.dart';
import 'package:wordperch_playground/reader/guest/hand_panel.dart';
import 'package:wordperch_playground/reader/guest/pause.dart';
import 'package:wordperch_playground/reader/guest/stage.dart';

import 'support/couch.dart';
import 'support/tv_line.dart';

const _question = 'Who keeps the lamp?';
const _answer = 'Mara keeps the lamp at the harbour until her brother returns.';

void main() {
  testWidgets('an answer asked on the phone stands large on the TV and Back '
      'takes it away', (tester) async {
    final line = TvLine();
    await Couch.app(tester, (couch) async {
      await couch.settle();
      expect(line.state['can'], containsAll(['show', 'key']));
      line.say('hear:on');
      await couch.settle(20);
      expect(find.text('Listening on your phone'), findsOneWidget);
      expect(couch.lit, ['Close']);
      line
        ..say('show:${TvLine.thread}')
        ..say('hear:off');
      await couch.settle(24);
      expect(find.byType(GuestStage), findsOneWidget);
      expect(find.text(_question), findsOneWidget);
      expect(find.textContaining('Mara keeps the lamp'), findsOneWidget);
      expect(find.text('An older question'), findsNothing);
      expect(find.text('Listening on your phone'), findsNothing);
      expect(line.state['showing'], TvLine.thread);
      await couch.back();
      await couch.settle();
      expect(find.byType(GuestStage), findsNothing);
      expect(line.state['showing'], isNull);
    }, replies: line.replies(_talk));
  });

  testWidgets('a second chat replaces the first and never mixes with it', (
    tester,
  ) async {
    final line = TvLine();
    const other = '0a1b2c3d-0000-4000-8000-0000000000bb';
    await Couch.app(
      tester,
      (couch) async {
        line.say('show:${TvLine.thread}');
        await couch.settle(24);
        expect(find.textContaining('Mara keeps the lamp'), findsOneWidget);
        line.say('show:$other');
        await couch.settle(24);
        expect(find.byType(GuestStage), findsOneWidget);
        expect(find.text('Who oiled the gate?'), findsOneWidget);
        expect(find.textContaining('Somebody who means'), findsOneWidget);
        expect(find.text(_question), findsNothing);
        expect(find.textContaining('Mara keeps the lamp'), findsNothing);
        expect(line.state['showing'], other);
      },
      replies: {
        ...line.replies(_talk),
        'GET display/me/ai/threads/$other': {
          'thread': {'id': other, 'title': 'The gate', 'mode': 'ask'},
          'messages': [
            {
              'id': 'q-9',
              'role': 'reader',
              'parts': [
                {'type': 'text', 'text': 'Who oiled the gate?'},
              ],
            },
            {
              'id': 'a-9',
              'role': 'assistant',
              'parts': [
                {'type': 'text', 'text': 'Somebody who means to come back.'},
              ],
            },
          ],
        },
      },
    );
  });

  testWidgets('the phone takes its answer off the TV again', (tester) async {
    final line = TvLine();
    await Couch.app(tester, (couch) async {
      line.say('show:${TvLine.thread}');
      await couch.settle(24);
      expect(find.byType(GuestStage), findsOneWidget);
      line.say('show:none');
      await couch.settle(20);
      expect(find.byType(GuestStage), findsNothing);
    }, replies: line.replies(_talk));
  });

  testWidgets('an answer nobody touches leaves the TV after five minutes', (
    tester,
  ) async {
    final line = TvLine();
    await Couch.app(tester, (couch) async {
      line.say('show:${TvLine.thread}');
      await couch.settle(24);
      expect(find.byType(GuestStage), findsOneWidget);
      for (var i = 0; i < 62; i++) {
        await tester.pump(const Duration(seconds: 5));
      }
      await couch.settle();
      expect(find.byType(GuestStage), findsNothing);
    }, replies: line.replies(_talk));
  });

  testWidgets('an older server is never sent what it does not know', (
    tester,
  ) async {
    final line = TvLine(takes: null);
    await Couch.app(tester, (couch) async {
      await couch.settle(20);
      expect(line.states, isNotEmpty);
      for (final state in line.states) {
        expect(state['can'], isNot(contains('show')));
        expect(state.keys, isNot(contains('showing')));
        expect(state.keys, isNot(contains('handoff')));
      }
    }, replies: line.replies(_talk));
  });

  testWidgets('a handover waits on the TV until the phone has opened it', (
    tester,
  ) async {
    final guest = TvGuest(ValueNotifier(null))..takesHandoffs = true;
    addTearDown(guest.dispose);
    final couch = await Couch.page(
      tester,
      Builder(
        builder: (context) => TextButton(
          onPressed: () => continueOnPhone(
            context,
            guest,
            HandKind.list,
            book: 'b-1',
            title: 'Salt Roads',
          ),
          child: const Text('go'),
        ),
      ),
    );
    await tester.tap(find.text('go'));
    await couch.settle();
    expect(find.text('Add to list'), findsOneWidget);
    expect(find.text('Continue on your phone'), findsOneWidget);
    expect(guest.handoff?.kind, 'list');
    guest.took(guest.handoff!.id);
    await couch.settle(4);
    expect(find.text('Open on your phone'), findsOneWidget);
    expect(guest.handoff, isNull);
    await tester.pump(const Duration(seconds: 3));
    await couch.settle();
    expect(find.text('Open on your phone'), findsNothing);
  });

  testWidgets('the menu of a book on Home hands its list to the phone', (
    tester,
  ) async {
    final line = TvLine();
    await Couch.app(tester, (couch) async {
      await couch.settle();
      await tester.tap(find.bySemanticsLabel('More').first);
      await couch.settle();
      await tester.tap(find.text('Add to collection'));
      await couch.settle();
      expect(tester.takeException(), isNull);
      await tester.tap(find.text('Add to list'));
      await couch.settle();
      expect(tester.takeException(), isNull);
      expect(find.text('Add to list'), findsOneWidget);
      expect(find.text('Add to collection'), findsNothing);
      expect(find.text('Read next'), findsNothing);
      expect(find.text('Continue on your phone'), findsOneWidget);
      expect((line.state['handoff'] as Map?)?['kind'], 'list');
    }, replies: line.replies(_talk));
  });

  test('an open chat page shows and hears for the phone itself', () async {
    var near = 0;
    final guest = TvGuest(
      ValueNotifier(null),
      phoneNear: () async => ++near > 0,
    );
    addTearDown(guest.dispose);
    expect(await guest.phoneNear(), isFalse);
    guest.takesHandoffs = true;
    expect(await guest.phoneNear(), isTrue);
    expect(near, 1);
    final page = _Page();
    guest
      ..seat(page)
      ..hear(on: true)
      ..show('t-1')
      ..hear(on: false);
    expect(page.heard, ['hear true', 't-1', 'hear false']);
    expect((guest.open, guest.showing), (false, 't-1'));
    guest.leave();
    expect(guest.showing, 't-1');
    guest.show(null);
    expect((guest.open, guest.showing), (false, null));
    guest
      ..show('t-2')
      ..unseat(_Page());
    expect(guest.showing, 't-2');
    guest.unseat(page);
    expect((guest.open, guest.showing), (false, null));
    guest.show('t-3');
    expect(guest.open, isTrue);
    final offer = guest.handOver(HandKind.chat, target: 't-3')!;
    guest.withdraw(offer);
    expect((guest.handoff, guest.taken.value), (null, null));
  });

  testWidgets('a handover nobody opens ends after ten minutes', (tester) async {
    final guest = TvGuest(ValueNotifier(null));
    addTearDown(guest.dispose);
    expect(guest.handOver(HandKind.problem), isNull);
    guest.takesHandoffs = true;
    expect(guest.handOver(HandKind.problem), isNotNull);
    await tester.pump(const Duration(minutes: 9));
    expect(guest.handoff, isNotNull);
    await tester.pump(const Duration(minutes: 2));
    expect(guest.handoff, isNull);
  });

  testWidgets('the book goes on after a reading time unless a key is pressed', (
    tester,
  ) async {
    var went = 0;
    final pause = GuestPause(
      waits: () => true,
      goOn: () => went++,
      rest: () {},
    );
    final time = Duration(seconds: GuestPause.readingTime(_answer) + 1);
    pause.answered(_answer);
    await tester.pump(time - const Duration(seconds: 4));
    expect(pause.left.value, isNotNull);
    pause.stay();
    await tester.pump(time);
    expect((went, pause.left.value), (0, null));
    pause
      ..fresh()
      ..answered(_answer);
    await tester.pump(time);
    expect(went, 1);
    pause.dispose();
  });
}

class _Page implements GuestSeat {
  final heard = <String>[];

  @override
  void show(String thread) => heard.add(thread);

  @override
  void hear({required bool on}) => heard.add('hear $on');
}

final Map<String, Object> _talk = {
  'thread': {
    'id': TvLine.thread,
    'title': 'The lamp',
    'book': null,
    'liveTask': null,
  },
  'messages': [
    for (final (i, (role, words)) in const [
      ('reader', 'An older question'),
      ('assistant', 'An older answer'),
      ('reader', _question),
      ('assistant', _answer),
    ].indexed)
      {
        'id': 'm-$i',
        'thread': TvLine.thread,
        'role': role,
        'createdAt': i,
        'parts': <Json>[
          {'type': 'text', 'text': words},
        ],
      },
  ],
};
