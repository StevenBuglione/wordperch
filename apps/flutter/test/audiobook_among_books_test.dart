import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/audiobooks.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/data/recorded_details.dart';
import 'package:wordperch_playground/reader/admin/same_book.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/chat/pick_book.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/front/home_opening.dart';
import 'package:wordperch_playground/reader/listening/heard_book.dart';
import 'package:wordperch_playground/reader/listening/heard_mark.dart';
import 'package:wordperch_playground/reader/recording_keep.dart';
import 'package:wordperch_playground/reader/search/result_tiles.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/reader/wide/book.dart';
import 'package:wordperch_playground/reader/wide/column.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/studio/music/replies.dart';
import 'package:wordperch_playground/ui/cut_at_word.dart';

import 'support/audiobook.dart';
import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/kept_sound.dart';
import 'support/music.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart' as fake;

const _phone = Size(402, 874);

Json _recorded(
  int id, {
  bool alone = true,
  int? percent,
  String? title,
  String format = 'mp3',
  bool playable = true,
}) => {
  ...FrontServer.book(
    id,
    title: title,
    status: percent == null ? 'unread' : 'reading',
    percent: percent ?? 0,
  ),
  'coverPath': '/x',
  'recording': {
    'id': 'night-ferry',
    'alone': alone,
    'playable': playable,
    'format': format,
    'narrator': 'Jonah Reed',
    'lengthMs': 6 * 3600000,
    'percent': ?percent,
    'leftMs': ?percent == null ? null : 7800000,
    'latest': percent != null,
  },
};

class _Shelf {
  _Shelf(this.first, {this.admin = false, this.locked = false}) {
    server = FrontServer(
      [first, ...FrontServer.shelf(9).skip(2)],
      home: {
        'featured': first,
        'reading': [first],
        'books': [first],
      },
      found: {
        'books': [first, FrontServer.book(3)],
        'groups': <Object>[],
        'passages': <Object>[],
        'notes': <Object>[],
      },
    );
  }
  final Json first;
  final bool admin;
  bool locked;
  late final FrontServer server;
  final audio = AudiobookServer()..elsewhere(0, 40000);
  final decided = <Object?>[];

  static http.Response _closed() =>
      http.Response('{"code":"owner_required"}', 403);

  static http.Response _said(Object body) => http.Response.bytes(
    utf8.encode(jsonEncode(body)),
    200,
    headers: {'content-type': 'application/json'},
  );

  http.Response? call(http.BaseRequest request) {
    final path = request.url.path
        .split('/api/v2/')
        .last
        .replaceFirst('display/', '');
    if (path == 'admin/overview' && locked) return _closed();
    if (path == 'me/admin' && admin) {
      return _said({
        'linked': true,
        'trusted': true,
        'open': !locked,
        'canLink': false,
        'canAsk': false,
        'password': true,
        'passkey': false,
        'deviceSecret': false,
      });
    }
    if (path == 'me/admin/open') {
      locked = false;
      return _said(const <String, Object>{});
    }
    if (path == 'admin/works/decisions' && locked) return _closed();
    if (path == 'admin/works/decisions') {
      decided.add(jsonDecode((request as http.Request).body));
      return http.Response('', 204);
    }
    if (path.endsWith('audiobooks/night-ferry')) {
      return _said({
        'audiobook': audio.book,
        'about': 'A crossing by night.',
        'leftOut': 0,
        'version': audio.version,
        'parts': audio.parts,
        'chapters': audio.chapters,
      });
    }
    if (path == 'books/1/loans') {
      return _said(const {
        'enabled': true,
        'borrowed': null,
        'lent': <Object>[],
        'candidates': <Object>[],
      });
    }
    if (path == 'me/books/1/marks') return _said(const <String, Object>{});
    if (path == 'books/1/detail') {
      return _said({
        'book': first,
        'canRead': !((first['recording'] as Json)['alone'] as bool),
        'sections': <Object>[],
        'notes': <Object>[],
      });
    }
    final reply = server.call(
      http.Request(
        request.method,
        request.url.replace(
          path: '/api/v2/$path',
          queryParameters: {
            for (final MapEntry(:key, :value)
                in request.url.queryParameters.entries)
              if (value != 'listening') key: value,
          },
        ),
      ),
    );
    if (path != 'books') return reply;
    final page = jsonDecode(reply!.body) as Json;
    final heard = request.url.queryParameters['status'] == 'listening';
    return _said({
      ...page,
      if (heard) 'books': [first],
      if (heard) 'total': 1,
      'counts': {...page['counts'] as Json, 'listening': 1},
    });
  }
}

Future<List<HeardBook>> _watch(PhoneTour tour) async {
  final opened = <HeardBook>[];
  tour.session.playRecording = (book) {
    opened.add(book);
    return true;
  };
  return opened;
}

Future<void> _open(
  WidgetTester tester,
  _Shelf shelf,
  Future<void> Function(PhoneTour tour) body, {
  SampleMusic? music,
  Size screen = _phone,
}) => PhoneTour.run(
  tester,
  body,
  screen: screen,
  state: shelf.admin ? 'owner' : 'reader',
  replies: {'*': shelf.call},
  music: music,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('a recording has its chapters on its page', () async {
    final server = AudiobookServer()..elsewhere(0, 40000);
    final shelf = AudiobookShelf(server.api, 'alice');
    final details = RecordedDetails.of(
      {
        'canRead': false,
        'book': _recorded(1),
        'sections': <Object>[],
        'notes': <Object>[],
      },
      await shelf.details('night-ferry'),
      1,
    );
    expect(
      [for (final one in details.sections) one['href']],
      ['heard:0', 'heard:1', 'heard:2'],
    );
    expect(
      [for (final one in details.sections) one['completed']],
      [true, false, false],
    );
    expect(details.opens, isTrue);
    expect(RecordedDetails.chapterOf('heard:2'), 2);
    expect(RecordedDetails.chapterOf('c2.xhtml'), isNull);
    expect(RecordedDetails.chapterOf(null), isNull);
  });

  testWidgets('Home resumes a recording and says what is left of it', (
    tester,
  ) async {
    await _open(tester, _Shelf(_recorded(1, percent: 41)), (tour) async {
      final opening = find.byType(HomeOpening);
      expect(opening, findsOne);
      expect(find.textContaining('2 h 10 min left'), findsWidgets);
      expect(
        find.descendant(of: opening, matching: find.byType(HeardMark)),
        findsNothing,
        reason: 'the large cover stays whole',
      );
      final opened = await _watch(tour);
      final other = fake.Recording();
      tour.session.heard.value = other;
      await tour.settle();
      other.toggle();
      await tour.settle();
      await tour.tap('Pause');
      expect(other.playing, isFalse);
      expect(opened, isEmpty);
    });
  });

  testWidgets('Listening lists only what can be heard, with a sign', (
    tester,
  ) async {
    await _open(tester, _Shelf(_recorded(1, percent: 41)), (tour) async {
      await tour.tap('Library');
      expect(find.bySemanticsLabel('Listening, 1 book'), findsOne);
      await tour.tap('Listening');
      final grid = find.byType(CoverGrid);
      expect(find.bySemanticsLabel('Tide 1, Audiobook'), findsOne);
      expect(
        find.descendant(of: grid, matching: find.byType(HeardMark)),
        findsOne,
      );
      final cover = tester.getSize(
        find.descendant(of: grid, matching: find.byType(BookCover)).first,
      );
      expect(cover.width, lessThan(cover.height * .7));
    });
  });

  testWidgets('the best match of a search is listened to', (tester) async {
    final first = _recorded(1);
    final shelf = _Shelf(first)..server.found['top'] = first;
    await _open(tester, shelf, (tour) async {
      final opened = await _watch(tour);
      await tour.tap('Search');
      await tester.enterText(find.byType(TextField).hitTestable(), 'tide');
      await tour.settle(20);
      expect(find.bySemanticsLabel(RegExp('best match')), findsOne);
      expect(find.text('Read'), findsNothing);
      await tester.tap(find.text('Listen'));
      await tour.settle();
      expect(opened, hasLength(1));
    });
  });

  testWidgets('a recording has a page with Listen and its chapters', (
    tester,
  ) async {
    await _open(tester, _Shelf(_recorded(1)), (tour) async {
      final book = CatalogBook.fromJson(_recorded(1));
      (tester.state(find.byType(Workspace)) as dynamic).open(book);
      await tour.settle();
      expect(find.textContaining('Read by Jonah Reed'), findsWidgets);
      expect(find.textContaining('6 h'), findsWidgets);
      expect(find.text('The Pier'), findsOne);
      expect(find.text('The Crossing'), findsOne);
      expect(find.text('Listen').hitTestable(), findsOne);
      expect(find.text('Start'), findsNothing);
    });
  });

  testWidgets('a format this device cannot play is told on Home and on the '
      'book page', (tester) async {
    addTearDown(() => unheardFormats.value = const {});
    final why = find.textContaining('in the Ogg format, which this device');
    await _open(tester, _Shelf(_recorded(1, percent: 41, format: 'ogg')), (
      tour,
    ) async {
      expect(why, findsNothing);
      unheardFormats.value = {'ogg'};
      await tour.settle();
      expect(
        find.descendant(of: find.byType(HomeOpening), matching: why),
        findsOne,
      );
      expect(
        find.descendant(
          of: find.byType(HomeOpening),
          matching: find.text('Resume'),
        ),
        findsNothing,
      );
      final book = CatalogBook.fromJson(
        _recorded(1, percent: 41, format: 'ogg'),
      );
      (tester.state(find.byType(Workspace)) as dynamic).open(book);
      await tour.settle();
      expect(why, findsWidgets);
      expect(find.text('Listen'), findsNothing);
      expect(find.text('Resume'), findsNothing);
      unheardFormats.value = const {};
      await tour.settle();
      expect(find.text('Resume'), findsWidgets);
    });
  });

  for (final (screen, platform, here) in const [
    (Size(402, 874), TargetPlatform.iOS, 'this iPhone'),
    (Size(1194, 834), TargetPlatform.iOS, 'this iPad'),
    (Size(402, 874), TargetPlatform.android, 'this device'),
  ]) {
    for (final alone in [true, false]) {
      testWidgets('chapters $here cannot play are named before play '
          '${alone ? 'when there is only the recording' : 'beside a text'}', (
        tester,
      ) async {
        addTearDown(() => unheardFormats.value = const {});
        unheardFormats.value = {'ogg'};
        tester.view.display
          ..devicePixelRatio = 1
          ..size = screen;
        addTearDown(tester.view.display.reset);
        final first = _recorded(1, alone: alone);
        final shelf = _Shelf(first);
        shelf.audio.parts = [
          file(1000, 60000),
          {...file(2000, 40000), 'mediaType': 'audio/ogg'},
        ];
        await _open(tester, shelf, screen: screen, (tour) async {
          final book = CatalogBook.fromJson(first);
          (tester.state(find.byType(Workspace)) as dynamic).open(book);
          await tour.settle();
          final said = find.text('1 chapter can’t play on $here.');
          expect(said, findsOne);
          expect(find.text('Can’t play here'), alone ? findsOne : findsNothing);
          unheardFormats.value = const {};
          await tour.settle();
          expect(said, findsNothing);
        });
      }, variant: TargetPlatformVariant.only(platform));
    }
  }

  test('a book with text is read where its recording cannot play', () {
    addTearDown(() => unheardFormats.value = const {});
    CatalogBook book() => CatalogBook.fromJson(
      _recorded(1, alone: false, percent: 41, format: 'opus'),
    );
    expect(book().heard, isNotNull);
    unheardFormats.value = {'opus'};
    expect(book().heard, isNull);
    expect(book().recording!.unheard, 'opus');
  });

  testWidgets('a long chapter name takes two lines, and nothing stands in '
      'for a description', (tester) async {
    const name = 'Advice from a Caterpillar on a Mushroom';
    final shelf = _Shelf(_recorded(1));
    shelf.audio.chapters = [
      chapter(0, 0, title: 'The Pier'),
      chapter(0, 30000, title: name),
      chapter(1, 0, title: 'The Crossing'),
    ];
    await _open(tester, shelf, (tour) async {
      final book = CatalogBook.fromJson(_recorded(1));
      (tester.state(find.byType(Workspace)) as dynamic).open(book);
      await tour.settle();
      final one = tester.getSize(find.text('The Pier'));
      final two = tester.renderObject<RenderParagraph>(
        find.descendant(of: find.text(name), matching: find.byType(RichText)),
      );
      expect(two.size.height, greaterThan(one.height * 1.7));
      expect(two.didExceedMaxLines, isFalse);
      expect(find.textContaining('3 chapters'), findsNothing);
    });
  });

  for (final window in const [
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    testWidgets('a recording has the same page at $window', (tester) async {
      await _open(tester, _Shelf(_recorded(1)), screen: window, (tour) async {
        final opened = await _watch(tour);
        tour.session.downloads = ListeningPhone(AudiobookServer()).downloads;
        final book = CatalogBook.fromJson(_recorded(1));
        (tester.state(find.byType(Workspace)) as dynamic).open(book);
        await tour.settle();
        final page = find.byType(WideBook);
        Finder there(Finder one) => find.descendant(of: page, matching: one);
        expect(there(find.textContaining('Read by Jonah Reed')), findsOne);
        expect(there(find.text('The Crossing')), findsOne);
        expect(
          there(find.byType(HeardMark)),
          findsNothing,
          reason: 'the large cover stays whole',
        );
        expect(
          find.descendant(
            of: there(find.byType(KeepRecording)),
            matching: find.byType(PhoneToggle),
          ),
          findsOne,
          reason: 'the switch looks like the one of a book',
        );
        await tester.tap(there(find.text('Listen')));
        await tour.settle();
        expect(opened, hasLength(1));
      });
    });

    testWidgets('a list of books keeps the margins at $window', (tester) async {
      await _open(tester, _Shelf(_recorded(1, percent: 41)), screen: window, (
        tour,
      ) async {
        await tour.visit(['library']);
        await tour.settle(20);
        await tour.tap('Unread');
        await tour.settle();
        final tiles = find.descendant(
          of: find.byType(CoverGrid),
          matching: find.byType(BookCover),
        );
        final side = WideColumn.side(tester.element(tiles.first));
        final first = tester.getRect(tiles.first);
        expect(first.left, greaterThanOrEqualTo(side));
        expect(first.width, lessThan(200));
      });
    });
  }

  testWidgets('a long title takes two lines and ends at a word', (
    tester,
  ) async {
    const title = 'The Clockwork Orchard and the Remarkable Winter';
    await tester.pumpWidget(
      const MaterialApp(
        home: Center(
          child: SizedBox(
            width: 116,
            child: CutAtWord(title, TextStyle(fontSize: 15), lines: 2),
          ),
        ),
      ),
    );
    final shown = tester.widget<Text>(find.byType(Text));
    final words = shown.data!.replaceFirst('\u2026', '');
    expect(shown.data, endsWith('\u2026'));
    expect(title, startsWith('$words '));
    expect(shown.semanticsLabel, title);
  });

  testWidgets('an admin puts a recording and its text together', (
    tester,
  ) async {
    final shelf = _Shelf(_recorded(1), admin: true);
    await _open(tester, shelf, (tour) async {
      (tester.state(find.byType(Workspace)) as dynamic).open(
        CatalogBook.fromJson(_recorded(1)),
      );
      await tour.settle();
      await tour.tap('Book actions');
      await tour.settle();
      await tour.tap('Add to the book I have…');
      await tour.settle();
      expect(find.widgetWithText(TextField, 'Tide 1'), findsOne);
      expect(
        find.descendant(
          of: find.byType(ChatBookPicker),
          matching: find.byType(BookMatch),
        ),
        findsOne,
        reason: 'only books to read are offered',
      );
      await tour.tap('Tide 3');
      expect(find.byType(SameBookPage), findsOne);
      expect(find.text('Keep apart'), findsNothing);
      expect(shelf.decided, isEmpty);
      await tour.tap('Make them one book');
      await tour.settle();
      expect(shelf.decided, [
        {'a': '3', 'b': '1', 'same': true},
      ]);
      expect(find.byType(SameBookPage), findsNothing);
    });
  });

  testWidgets('an admin confirms with a password when that is needed', (
    tester,
  ) async {
    final shelf = _Shelf(_recorded(1), admin: true, locked: true);
    await _open(tester, shelf, (tour) async {
      (tester.state(find.byType(Workspace)) as dynamic).open(
        CatalogBook.fromJson(_recorded(1)),
      );
      await tour.settle();
      await tour.steps(['Book actions', 'Add to the book I have…', 'Tide 3']);
      await tour.tap('Make them one book');
      await tour.settle();
      expect(shelf.decided, isEmpty);
      expect(find.text('Make two entries one book'), findsWidgets);
      await tester.enterText(find.byType(EditableText).last, 'a password');
      await tour.settle();
      await tour.tap('Continue');
      await tour.settle();
      expect(shelf.decided, [
        {'a': '3', 'b': '1', 'same': true},
      ]);
    });
  });

  testWidgets('a reader who is not an admin is not asked', (tester) async {
    await _open(tester, _Shelf(_recorded(1)), (tour) async {
      (tester.state(find.byType(Workspace)) as dynamic).open(
        CatalogBook.fromJson(_recorded(1)),
      );
      await tour.settle();
      await tour.tap('Book actions');
      await tour.settle();
      expect(find.text('Add to the book I have…'), findsNothing);
      expect(find.text('Read next'), findsWidgets);
    });
  });

  testWidgets('a recording offers only what can be done with one', (
    tester,
  ) async {
    await _open(
      tester,
      music: RecordedMusic(),
      _Shelf(_recorded(1, percent: 41)),
      (tour) async {
        (tester.state(find.byType(Workspace)) as dynamic).open(
          CatalogBook.fromJson(_recorded(1, percent: 41)),
        );
        await tour.settle();
        await tour.tap('Book actions');
        await tour.settle();
        expect(find.text('Start over'), findsOne);
        expect(find.text('Lend'), findsNothing);
        expect(find.text('Keep on this device'), findsNothing);
        await tester.tapAt(const Offset(200, 860));
        await tour.settle();
        await tour.tap('Details');
        await tour.settle();
        expect(find.text('Music while you read'), findsOne);
        expect(find.text('Download original'), findsNothing);
        expect(find.textContaining('41% read'), findsNothing);
        expect(find.textContaining('2 h 10 min left'), findsWidgets);
      },
    );
  });

  testWidgets('the TV says how much of a recording is left', (tester) async {
    final shelf = _Shelf(_recorded(1, percent: 41));
    await Couch.app(tester, replies: {'*': shelf.call}, (couch) async {
      expect(find.textContaining('2h 10m'), findsWidgets);
      expect(find.textContaining('Continue listening'), findsWidgets);
      expect(find.text('Continue reading'), findsNothing);
    });
  });
}
