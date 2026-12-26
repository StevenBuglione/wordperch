import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/listening/play_book.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/studio/music/replies.dart';

import 'support/audiobook.dart';
import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/tv_evening.dart';
import 'support/tv_household.dart';

final _ferry = CatalogBook.fromJson({
  ...FrontServer.book(1, title: 'The Night Ferry'),
  'coverPath': '/x',
  'recording': {
    'id': 'night-ferry',
    'alone': true,
    'playable': true,
    'narrator': 'Jonah Reed',
    'lengthMs': 100000,
    'latest': false,
  },
});

class _Evening {
  _Evening(this.couch, this.house, this.audio, this.outputs);
  final Couch couch;
  final TvHousehold house;
  final AudiobookServer audio;
  final List<Ear> outputs;
  WidgetTester get tester => couch.tester;

  Ear get ferry => outputs.firstWhere(
    (one) => one.sounds.any((sound) => sound.path.contains('audiobooks')),
  );
  Iterable<Ear> get music => outputs.where((one) => one != ferry);
  LibrarySession get session =>
      tester.widget<DiscoveryView>(find.byType(DiscoveryView)).session;

  Future<void> listen() async {
    final context = tester.element(find.byType(DiscoveryView));
    unawaited(playBook(context, session, _ferry));
    await couch.settle(20);
    expect(find.byType(HeardPage), findsOneWidget);
    ferry.hear(12);
    await couch.settle(4);
    expect(ferry.playing, isTrue);
    expect(music, isNotEmpty, reason: 'music plays under the voice');
    expect(ferry.shown?.title, 'The Pier');
  }

  void nothingLeft() {
    for (final one in outputs) {
      expect(one.playing, isFalse);
      expect(one.disposed, isTrue);
    }
    expect(find.textContaining('Ferry', skipOffstage: false), findsNothing);
    expect(find.textContaining('Pier', skipOffstage: false), findsNothing);
  }
}

void main() {
  Future<void> together(
    WidgetTester tester,
    Future<void> Function(_Evening evening, Member alex, Member sam) body,
  ) {
    final audio = AudiobookServer(display: true);
    final alex = Member(
      'a',
      'Alex',
      music: SampleMusic(step: 'on'),
      own: (request) async => request.url.path.contains('audiobooks/')
          ? audio.answer(request)
          : null,
    );
    final sam = Member('s', 'Sam');
    final house = TvHousehold([alex]);
    final outputs = <Ear>[];
    final vault = Shelf()
      ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
    return runZoned(
      () => evening(tester, house, vault, (couch, _) async {
        await openPeople(couch);
        await couch.press(Remote.arrowDown);
        await couch.press(Remote.select);
        house.pairs = sam;
        await couch.settle(50);
        await openPeople(couch);
        await couch.press(Remote.select);
        await couch.settle(30);
        expect(names('Alex'), findsWidgets);
        await body(_Evening(couch, house, audio, outputs), alex, sam);
      }),
      zoneValues: {
        MusicOutput: () {
          outputs.add(Ear());
          return outputs.last;
        },
      },
    );
  }

  testWidgets(
    'a switch ends the recording of Alex and keeps their place',
    (tester) => together(tester, (evening, alex, sam) async {
      final couch = evening.couch;
      await evening.listen();
      await couch.back();
      await couch.settle(10);
      expect(evening.ferry.playing, isTrue, reason: 'it goes on over Home');
      evening.ferry.hear(21);
      await couch.settle(2);
      await openPeople(couch);
      await couch.press(Remote.select);
      await couch.settle(30);
      expect(names('Sam'), findsWidgets);
      evening.nothingLeft();
      expect(evening.session.heard.value, isNull);
      expect(evening.audio.place?['atMs'], 21000);
      final left = evening.house.log.lastIndexOf('Alex left');
      expect(left, isNonNegative);
      final asked = alex.seen.length, saves = evening.audio.saves.length;
      for (var i = 0; i < 40; i++) {
        await tester.pump(const Duration(seconds: 1));
      }
      expect(alex.seen, hasLength(asked), reason: 'nobody saves for Alex now');
      expect(evening.audio.saves, hasLength(saves));
    }),
  );

  testWidgets(
    'taking Alex off from a phone ends a recording that is open',
    (tester) => together(tester, (evening, alex, sam) async {
      await evening.listen();
      alex.there = false;
      for (var i = 0; i < 62; i++) {
        await tester.pump(const Duration(seconds: 1));
      }
      await evening.couch.settle(30);
      expect(find.text('Who’s reading?'), findsOneWidget);
      evening.nothingLeft();
    }),
  );
}
