import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_store.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/clear_view.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook/steps.dart';
import 'package:wordperch_playground/reader/composer/desk.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/notebook/doors.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/voice/open_note.dart';

import 'queue_fixture.dart';
import 'support/fake_pages.dart';

class _Talk extends LiveTalk {
  _Talk(super.desk, this.pages);
  final PageDesk pages;
  @override
  OpenNote get note => _note;
  late final _note = OpenNote(pages.reach);
  @override
  bool get reachable => true;
  @override
  void getReady() {}
}

void main() {
  testWidgets('every note is in the clear before it is said to be there', (
    t,
  ) async {
    t.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(390, 844);
    addTearDown(t.view.reset);
    final remote = FakePages();
    remote.pages['p'] = NotePage(
      card: const PageCard({'id': 'p', 'title': 'Tides', 'revision': 1}),
      blocks: [
        for (var i = 0; i < 60; i++)
          PageBlock(id: 'l$i', text: 'Line $i of what is already here'),
      ],
    );
    final pages = PageDesk(
      remote,
      PageStore(MemoryStore(), 'r'),
      calm: Duration.zero,
    );
    final session = LibrarySession(
      Access(
        Api(
          Uri.parse('http://localhost'),
          client: MockClient((_) async => http.Response('{}', 404)),
        ),
        browser: false,
      ),
      ReaderIdentity.fromJson({
        'id': 'r',
        'name': 'Reader',
        'role': 'reader',
        'permissions': {'intelligence': false},
      }),
    );
    final desk = ChatDesk(
      session,
      consent: () async => true,
      connect: () async {},
      phrase: (action) => action.name,
      store: MemoryStore(),
    );
    final live = _Talk(desk, pages);
    final writer = pages.open('p');
    await t.pumpWidget(
      MaterialApp(
        locale: const Locale('en'),
        supportedLocales: [const Locale('en')],
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: NotePageView(
          NotesDoors(
            session: session,
            visit: (_, _, _) {},
            ask: null,
            library: () {},
            live: live,
          ),
          writer,
        ),
      ),
    );
    await t.pump(const Duration(seconds: 1));

    Future<Sight?> lands(String change, int revision) async {
      Sight? sight;
      unawaited(
        live.note.shows('p', change, revision).then((seen) => sight = seen),
      );
      for (var i = 0; i < 200 && sight == null; i++) {
        await t.pump(const Duration(milliseconds: 16));
      }
      return sight;
    }

    double placeOf(String words) =>
        t.getRect(find.text(words, findRichText: true).first).top;

    Future<void> shows(String change, int revision, String words) async {
      expect(await lands(change, revision), Sight.showing);
      final line = t.getRect(find.text(words, findRichText: true).first);
      expect(line.top, greaterThanOrEqualTo(60), reason: words);
      expect(line.bottom, lessThanOrEqualTo(844 - 104), reason: words);
    }

    remote.elsewhere('p', [
      ...remote.pages['p']!.blocks,
      const PageBlock(id: 'one', text: 'Written first', byAgent: true),
    ]);
    await shows('c1', 2, 'Written first');
    final before = find.text(
      'Line 52 of what is already here',
      findRichText: true,
    );
    expect(before, findsOneWidget);
    expect(
      t.getRect(before.first).top,
      greaterThan(0),
      reason: 'it goes no further than it has to',
    );
    remote.elsewhere('p', [
      const PageBlock(id: 'two', text: 'Written at the top', byAgent: true),
      ...remote.pages['p']!.blocks,
    ]);
    await shows('c2', 3, 'Written at the top');

    const held = 'Line 3 of what is already here';
    await t.pump(const Duration(seconds: 6));
    await t.tapAt(t.getCenter(find.text(held, findRichText: true).first));
    await t.pump(const Duration(milliseconds: 600));
    const nearby = 'Line 4 of what is already here';
    final still = placeOf(nearby);
    remote.elsewhere('p', [
      ...remote.pages['p']!.blocks,
      const PageBlock(id: 'three', text: 'Written below', byAgent: true),
    ]);
    expect(await lands('c3', 4), Sight.below, reason: 'the reader is typing');
    await t.pump(const Duration(seconds: 1));
    expect(placeOf(nearby), still, reason: 'the page never jumps');
    expect(find.text('Added below'), findsOneWidget);
    await t.tap(find.text('Added below'));
    for (var i = 0; i < 120; i++) {
      await t.pump(const Duration(milliseconds: 16));
    }
    expect(placeOf('Written below'), inInclusiveRange(60, 740));
    expect(find.text('Added below'), findsNothing);

    await t.pump(const Duration(seconds: 3));
    final finger = await t.startGesture(const Offset(200, 300));
    await finger.moveBy(const Offset(0, 30));
    await finger.moveBy(const Offset(0, 60));
    await t.pump();
    remote.elsewhere('p', [
      const PageBlock(id: 'four', text: 'Written above', byAgent: true),
      ...remote.pages['p']!.blocks,
    ]);
    expect(await lands('c4', 5), Sight.above, reason: 'they are scrolling');
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('Added above'), findsOneWidget);
    await finger.up();
    await t.pump(const Duration(seconds: 3));
    final writing = pages.open('p')..act(const [RemoveBlock('four')]);
    await t.pump(const Duration(milliseconds: 600));
    await t.pump(const Duration(milliseconds: 600));
    pages.close(writing);

    await t.pumpWidget(const SizedBox());
    pages.close(writer);
    live.dispose();
    desk.dispose();
    pages.dispose();
    await t.pump(const Duration(seconds: 10));
  });
}
