import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/offline_home.dart';
import 'package:wordperch_playground/reader/recording_keep.dart';
import 'package:wordperch_playground/reader/saved_settings.dart';

import 'queue_fixture.dart';
import 'support/audiobook.dart';
import 'support/kept_sound.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874), _id = 'night-ferry';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> page(
    WidgetTester tester,
    AudiobookServer server,
    Future<void> Function(PhoneTour tour, ListeningPhone phone) look, {
    bool browser = false,
    CatalogBook? book,
  }) => PhoneTour.run(tester, screen: _phone, (tour) async {
    final phone = ListeningPhone(server);
    final downloads = browser
        ? Downloads(
            SavedBooks(MemoryStore(), NoBooks(), 'alice'),
            server.api,
            'alice',
            allowed: true,
            network: phone.network,
          )
        : phone.downloads;
    await tour.show(
      Scaffold(
        body: Center(child: KeepRecording(downloads, book ?? heardBook)),
      ),
    );
    await tour.settle();
    await look(tour, phone);
    if (!browser) phone.downloads.dispose();
    await tester.pump(const Duration(seconds: 5));
  });

  Future<void> flip(PhoneTour tour) async {
    await tour.tester.tap(find.byType(Switch));
    await tour.settle();
  }

  testWidgets(
    'a small recording is kept at once and can be removed',
    (tester) => page(tester, AudiobookServer(), (tour, phone) async {
      expect(find.text('Keep on this device'), findsOne);
      expect(find.text('Listen without your server.'), findsOne);
      await flip(tour);
      expect(find.text('Available offline. Uses 3 KB here.'), findsOne);
      await flip(tour);
      expect(find.text('Listen without your server.'), findsOne);
      expect(await phone.keeper.kept.all(), isEmpty);
    }),
  );

  testWidgets(
    'it says how far it is and stops when asked',
    (tester) =>
        page(tester, AudiobookServer()..breaksAfter = 3, (tour, phone) async {
          await flip(tour);
          expect(find.text('Waiting for your server. 33% is saved.'), findsOne);
          await flip(tour);
          expect(find.text('Stop saving this recording?'), findsOne);
          await tour.tester.tap(find.text('Stop saving'));
          await tour.settle();
          expect(find.text('Listen without your server.'), findsOne);
          expect((phone.sounds as MemorySounds).kept, isEmpty);
        }),
  );

  for (final (choice, left) in [
    ('Resume saving', 'Available offline. Uses 3 KB here.'),
    ('Remove download', 'Listen without your server.'),
    ('Cancel', 'Paused. 33% is saved.'),
  ]) {
    testWidgets(
      'a paused one offers to go on or to be removed: $choice',
      (tester) => page(tester, AudiobookServer()..breaksAfter = 3, (
        tour,
        phone,
      ) async {
        await flip(tour);
        await phone.keeper.pause(_id);
        await tour.settle();
        expect(find.text('Paused. 33% is saved.'), findsOne);
        phone.server.breaksAfter = -1;
        await flip(tour);
        expect(find.text('33% of this recording is on this device.'), findsOne);
        await tour.tester.tap(find.text(choice));
        await tour.settle();
        expect(find.text(left), findsOne);
      }),
    );
  }

  testWidgets(
    'a large one says its size first',
    (tester) => page(
      tester,
      AudiobookServer()..parts = [file(412000000, 60000), file(1, 40000)],
      (tour, phone) async {
        await flip(tour);
        expect(find.text('This recording is 412 MB'), findsOne);
        await tour.tester.tap(find.text('Cancel'));
        await tour.settle();
        expect(phone.server.asked, isEmpty);
        expect(await phone.keeper.kept.all(), isEmpty);
      },
    ),
  );

  testWidgets(
    'mobile data needs a yes',
    (tester) => page(tester, AudiobookServer(), (tour, phone) async {
      phone.network.free = false;
      await flip(tour);
      expect(find.text('Use mobile data?'), findsOne);
      expect(find.textContaining('This recording is 3 KB'), findsOne);
      expect(phone.server.asked, isEmpty);
      await tour.tester.tap(find.text('Use mobile data'));
      await tour.settle();
      expect(await phone.keeper.kept.whole(_id), isNotNull);
    }),
  );

  group('files this device can\'t play', () {
    const said =
        'These files are in the Ogg format, which this device can’t play. '
        'You can listen on an Android device, or in Chrome on a computer.';
    AudiobookServer ogg() => AudiobookServer()
      ..parts = [
        for (final part in [file(1000, 60000), file(2000, 40000)])
          {...part, 'mediaType': 'audio/ogg'},
      ];
    void answers(bool plays) {
      addTearDown(() {
        whenFormatNeeded = null;
        unheardFormats.value = const {};
      });
      whenFormatNeeded = (format) => Future.delayed(
        const Duration(milliseconds: 10),
        () => plays ? null : unheardFormats.value = {format},
      );
    }

    testWidgets('it says so before anything is saved', (tester) async {
      await page(tester, ogg(), (tour, phone) async {
        answers(false);
        await flip(tour);
        expect(find.text(said), findsOne);
        expect(phone.server.asked, isEmpty);
        expect(await phone.keeper.kept.all(), isEmpty);
      });
    });

    testWidgets('a device that plays them keeps them', (tester) async {
      await page(tester, ogg(), (tour, phone) async {
        answers(true);
        await flip(tour);
        expect(await phone.keeper.kept.whole(_id), isNotNull);
      });
    });

    testWidgets('one kept earlier says so without the server', (tester) async {
      await PhoneTour.run(tester, screen: _phone, (tour) async {
        final phone = ListeningPhone(ogg());
        await phone.keep();
        await tour.settle();
        final books = await phone.downloads.items();
        expect(books.single.book.recording!.format, 'ogg');
        await tour.show(
          OfflineHome(
            Uri.parse('https://library.example'),
            (reader: 'alice', books: books),
            () {},
            prepared: (session) => session.downloads = phone.downloads,
          ),
        );
        answers(false);
        await tour.settle();
        phone.server.away = true;
        await tester.tap(find.text('The Night Ferry'));
        await tour.settle();
        expect(find.text(said), findsWidgets);
      });
    });
  });

  testWidgets(
    'a browser says that it cannot',
    (tester) => page(tester, AudiobookServer(), browser: true, (
      tour,
      phone,
    ) async {
      expect(find.textContaining('A browser can’t keep recordings'), findsOne);
      expect(tour.tester.widget<Switch>(find.byType(Switch)).onChanged, isNull);
    }),
  );

  testWidgets(
    'a book with a text names the recording',
    (tester) => page(
      tester,
      AudiobookServer(),
      book: CatalogBook.fromJson({
        'id': 'book-1',
        'title': 'The Night Ferry',
        'library': 'folder-1',
        'recording': {
          'id': _id,
          'alone': false,
          'playable': true,
          'latest': false,
        },
      }),
      (tour, phone) async {
        expect(find.text('Keep the recording here'), findsOne);
      },
    ),
  );

  testWidgets(
    'the saved list names it and its reader-facing size',
    (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
      final phone = ListeningPhone(AudiobookServer());
      await phone.keep();
      await tour.settle();
      await tour.show(SavedSettings(phone.downloads));
      await tour.settle();
      expect(find.text('The Night Ferry'), findsOne);
      expect(find.text('Mara Ellison, 3 KB'), findsOne);
      phone.downloads.dispose();
    }),
  );

  for (final wide in [false, true]) {
    Future<void> stored(
      WidgetTester tester,
      Future<void> Function(PhoneTour tour, ListeningPhone phone) look,
    ) => PhoneTour.run(tester, screen: wide ? const Size(1440, 900) : _phone, (
      tour,
    ) async {
      final phone = ListeningPhone(AudiobookServer()..breaksAfter = 3);
      await phone.keep();
      await tour.settle();
      await phone.keeper.pause(_id);
      phone.server.breaksAfter = -1;
      await tour.show(SavedSettings(phone.downloads));
      await tour.settle();
      await look(tour, phone);
      phone.downloads.dispose();
    });
    const said = 'Paused, 33%';
    final kind = wide ? 'a wide screen' : 'a phone';

    testWidgets(
      'on $kind a paused one is counted, and goes on when tapped',
      (tester) => stored(tester, (tour, phone) async {
        expect(find.text(said), findsOne);
        expect(find.text('1 KB'), findsExactly(2));
        await tour.tester.tap(find.text('The Night Ferry'));
        await tour.settle();
        expect(find.textContaining('Paused'), findsNothing);
        expect(find.text('Mara Ellison, 3 KB'), findsOne);
        expect(await phone.keeper.kept.whole(_id), isNotNull);
      }),
    );

    testWidgets(
      'on $kind a paused one asks before it goes on over mobile data',
      (tester) => stored(tester, (tour, phone) async {
        phone.network.free = false;
        await tour.tester.tap(find.text('The Night Ferry'));
        await tour.settle();
        expect(find.text('Use mobile data?'), findsOne);
        await tour.tester.tap(find.text('Cancel'));
        await tour.settle();
        expect(find.text(said), findsOne);
      }),
    );

    testWidgets(
      'on $kind a paused one can be removed',
      (tester) => stored(tester, (tour, phone) async {
        if (wide) {
          await tour.tester.tap(find.text('Remove'));
        } else {
          await tour.tester.drag(
            find.text('The Night Ferry'),
            const Offset(-330, 0),
          );
        }
        await tour.settle();
        expect(find.text('Remove The Night Ferry from this device?'), findsOne);
        await tour.tester.tap(find.text('Remove').last);
        await tour.settle();
        expect(find.text('The Night Ferry'), findsNothing);
        expect(find.text('0 KB'), findsOne);
        expect((phone.sounds as MemorySounds).kept, isEmpty);
      }),
    );
  }

  testWidgets(
    'holding a paused one offers to go on or to remove it',
    (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
      final phone = ListeningPhone(AudiobookServer()..breaksAfter = 3);
      await phone.keep();
      await tour.settle();
      await phone.keeper.pause(_id);
      phone.server.breaksAfter = -1;
      await tour.show(SavedSettings(phone.downloads));
      await tour.settle();
      await tester.longPress(find.text('The Night Ferry'));
      await tour.settle();
      expect(find.text('Remove'), findsOne);
      await tester.tap(find.text('Resume saving'));
      await tour.settle();
      expect(await phone.keeper.kept.whole(_id), isNotNull);
      phone.downloads.dispose();
    }),
  );

  testWidgets(
    'one still being saved is listed and pauses when tapped',
    (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
      final phone = ListeningPhone(AudiobookServer()..breaksAfter = 3);
      await phone.keep();
      await tour.show(SavedSettings(phone.downloads));
      await tour.settle();
      expect(find.text('Waiting for your server. 33% is saved.'), findsOne);
      await tester.tap(find.text('The Night Ferry'));
      await tour.settle();
      expect(find.text('Paused, 33%'), findsOne);
      phone.downloads.dispose();
      await tester.pump(const Duration(seconds: 5));
    }),
  );

  testWidgets(
    'without the server it is found, played and left',
    (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
      final phone = ListeningPhone(AudiobookServer());
      await phone.keep();
      await tour.settle();
      final books = await phone.downloads.items();
      await tour.show(
        OfflineHome(
          Uri.parse('https://library.example'),
          (reader: 'alice', books: books),
          () {},
          prepared: (session) => session.downloads = phone.downloads,
        ),
      );
      await tour.settle();
      expect(
        find.text('You can still read and hear what’s saved on this device.'),
        findsOne,
      );
      phone.server.away = true;
      await tour.tester.tap(find.text('The Night Ferry'));
      await tour.settle();
      expect(find.byType(HeardPage), findsOne);
      expect(find.text('The Pier'), findsWidgets);
      await tour.tap('Close book');
      await tour.settle();
      expect(find.byType(HeardPage), findsNothing);
    }),
  );
}
