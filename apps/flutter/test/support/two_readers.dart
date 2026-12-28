import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/admin_door.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/biometrics.dart' show NoBiometrics;
import 'package:wordperch_playground/data/chat_drafts.dart';
import 'package:wordperch_playground/data/note_drafts.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/erased_reader.dart';
import 'package:wordperch_playground/data/offline/left_places.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/signed_out.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/recent_finds.dart';
import 'package:wordperch_playground/data/recent_searches.dart';
import 'package:wordperch_playground/data/unread_chats.dart';
import 'package:wordperch_playground/data/unsent_words.dart';
import 'package:wordperch_playground/domain/chat_draft.dart';

import 'note_draft.dart';

class ShelfFiles implements BookFiles {
  final contents = <String, String>{};
  @override
  Future<String?> read(String name) async => contents[name];
  @override
  Future<void> put(String name, String value) async => contents[name] = value;
  @override
  Future<void> remove(String name) async => contents.remove(name);
}

typedef Seen = ({
  String? note,
  String? answer,
  Map<String, ChatDraft> drafts,
  String? place,
  Set<String> unread,
  List<String> searches,
  List<RecentFind> finds,
  List<String> books,
});

const Json _saved = {
  'bookId': 'harbor',
  'title': 'The Harbor',
  'editionId': 'new',
  'manifest': {'editionId': 'new', 'title': 'The Harbor', 'chapters': <Json>[]},
  'savedAt': 1,
  'texts': <String, String>{},
};

final _server = Uri.parse('https://books.example');

class Device {
  Device(this.store);
  final QueueStore store;
  final files = ShelfFiles();
  final ann = _key('https://books.example', 'ann'),
      bob = _key('https://books.example', 'bob'),
      elsewhere = _key('https://other.example', 'ann');

  static String _key(String server, String id) =>
      ownerKey(Uri.parse(server), id, display: false);

  SavedBooks books(String reader) => SavedBooks(store, files, reader);

  Future<void> arrive(String reader) => books(reader).connect();
  Future<void> leave() => rememberOwner(store, null);
  Future<void> signOut(String reader) async {
    await leave();
    await books(reader).leave();
  }

  Future<bool> signedOutElsewhere() {
    final api = Api(
      _server,
      client: MockClient(
        (_) async => http.Response('{"state":"signed_out_remotely"}', 200),
      ),
    );
    return leaveIfSignedOutRemotely(
      api,
      store: () => store,
      files: () => files,
      sounds: () => null,
      door: AdminDoor(api, biometrics: const NoBiometrics()),
      adding: () async {},
    );
  }

  Future<List<(String, String, int)>> places(String reader) async {
    String? kept;
    final key = LeftPlaces.keyFor(reader);
    await store.access([key], (bucket) => kept = bucket[key]);
    return [
      for (final place in (jsonDecode(kept ?? '[]') as List).cast<Json>())
        (
          place['bookId'] as String,
          place['href'] as String,
          place['offset'] as int,
        ),
    ];
  }

  Future<void> use(String reader) async {
    await ChatDrafts(store, reader).keep(
      'a',
      const ChatDraft(
        'Only for me',
        [],
        queue: [QueuedWords('And this next', [], null)],
      ),
      place: 'a',
    );
    await NoteDrafts(store, reader).keep(noteDraft('Only my note'));
    await UnsentWords(
      store,
      reader,
    ).keep('test/a', from: [''], now: ['Only my answer']);
    await UnreadChats(store, reader).keep({'a'});
    await RecentSearches(store, reader).add('divorce');
    await RecentFinds(
      store,
      reader,
    ).add(const RecentFind(FindKind.author, 'jo', 'Jo Park', []));
    await books(reader).keep(_saved);
  }

  Future<Seen> look(String reader) async {
    final drafts = ChatDrafts(store, reader);
    final place = await drafts.place();
    final searches = RecentSearches(store, reader),
        finds = RecentFinds(store, reader);
    await searches.load();
    await finds.load();
    var titles = const <String>[];
    try {
      titles = [for (final book in await books(reader).list()) book.id];
    } on Object catch (_) {}
    return (
      note: (await NoteDrafts(store, reader).find('note-1'))?.entry.front,
      answer: (await UnsentWords(
        store,
        reader,
      ).find('test/a', from: ['']))?.single,
      drafts: drafts.all,
      place: place,
      unread: await UnreadChats(store, reader).read(),
      searches: searches.items,
      finds: finds.items,
      books: titles,
    );
  }
}

void expectNothing(Seen seen) {
  expect(seen.note, isNull);
  expect(seen.answer, isNull);
  expect(seen.drafts, isEmpty);
  expect(seen.place, isNull);
  expect(seen.unread, isEmpty);
  expect(seen.searches, isEmpty);
  expect(seen.finds, isEmpty);
  expect(seen.books, isEmpty);
}

void expectOwnWriting(Seen seen) {
  expect(seen.note, 'Only my note');
  expect(seen.answer, 'Only my answer');
  expect(seen.drafts['a']?.text, 'Only for me');
  expect(seen.drafts['a']?.queue.single.text, 'And this next');
  expect(seen.place, 'a');
  expect(seen.unread, {'a'});
}

void twoReaders(
  QueueStore Function() open,
  void Function(String, String) put,
  void Function() reset,
) {
  test('the next reader sees nothing the last one did', () async {
    final device = Device(open());
    await device.arrive(device.ann);
    await device.use(device.ann);
    final own = await device.look(device.ann);
    expectOwnWriting(own);
    expect(own.books, ['harbor']);
    expect(own.searches, ['divorce']);

    await device.leave();
    await device.arrive(device.bob);
    expectNothing(await device.look(device.bob));
    expect(device.files.contents, isEmpty);

    await device.leave();
    await device.arrive(device.ann);
    expectOwnWriting(await device.look(device.ann));
  });

  test('nor when the last one’s session ended by itself', () async {
    final device = Device(open());
    await device.arrive(device.ann);
    await device.use(device.ann);
    await device.arrive(device.bob);
    expectNothing(await device.look(device.bob));
  });

  test('nor the same name on another server', () async {
    final device = Device(open());
    await device.arrive(device.ann);
    await device.use(device.ann);
    await device.leave();
    await device.arrive(device.elsewhere);
    expectNothing(await device.look(device.elsewhere));
  });

  test('a deleted profile leaves nothing it wrote, and nobody else’s goes '
      'with it', () async {
    final device = Device(open());
    await device.arrive(device.bob);
    await device.use(device.bob);
    await device.leave();
    await device.arrive(device.ann);
    await device.use(device.ann);
    await device.signOut(device.ann);
    await eraseReader(device.store, device.ann);
    expectNothing(await device.look(device.ann));
    expectOwnWriting(await device.look(device.bob));
  });

  test('signing out removes the books kept here at once, and the reader’s '
      'own chats and notes wait', () async {
    final device = Device(open());
    await device.arrive(device.ann);
    await device.use(device.ann);
    await device.signOut(device.ann);
    expect(device.files.contents, isEmpty);
    await device.store.access(['saved.books'], (kept) {
      expect(kept['saved.books'], isNull);
    });
    await device.arrive(device.ann);
    final back = await device.look(device.ann);
    expect(back.books, isEmpty);
    expectOwnWriting(back);
  });

  for (final (how, signOut) in [
    ('here', (Device device) => device.signOut(device.ann)),
    ('from another device', (Device device) => device.signedOutElsewhere()),
  ]) {
    test('a sign-out $how removes the books and keeps a place not sent yet '
        'for its reader', () async {
      final device = Device(open());
      await device.arrive(device.ann);
      await device.use(device.ann);
      await device.books(device.ann).keep({
        ..._saved,
        'bookId': 'quay',
        'placeUnsent': true,
        'place': {'href': 'b', 'offset': 7, 'revision': 2},
      });
      await signOut(device);
      expect(device.files.contents, isEmpty);
      expect(await lastReader(device.store, _server), isNull);
      expect(await device.places(device.ann), [('quay', 'b', 7)]);
      await device.arrive(device.bob);
      expect(await device.places(device.bob), isEmpty);
      await device.leave();
      await device.arrive(device.ann);
      expect(await device.places(device.ann), [('quay', 'b', 7)]);
    });
  }

  test(
    'a damaged book does not keep the others here after a sign-out',
    () async {
      final device = Device(open());
      await device.arrive(device.ann);
      await device.use(device.ann);
      await device.books(device.ann).keep({
        ..._saved,
        'bookId': 'quay',
        'placeUnsent': true,
        'place': {'href': 'b', 'offset': 7, 'revision': 2},
      });
      device.files.contents['book-harbor'] = '{';
      await device.signOut(device.ann);
      expect(device.files.contents, isEmpty);
      expect(await device.places(device.ann), [('quay', 'b', 7)]);
    },
  );

  test('one reader’s sign-out leaves another’s books alone', () async {
    final device = Device(open());
    await device.arrive(device.bob);
    await device.use(device.bob);
    await device.books(device.ann).leave();
    expect((await device.look(device.bob)).books, ['harbor']);
  });

  test('saved books wait for a reader whose sign-in only ran out', () async {
    final device = Device(open());
    await device.arrive(device.ann);
    await device.use(device.ann);
    await device.leave();
    await device.arrive(device.ann);
    expect((await device.look(device.ann)).books, ['harbor']);
  });

  for (final next in ['another reader', 'another server']) {
    test('a place not sent yet waits for its reader while $next is here, '
        'who can keep books and places of their own', () async {
      final device = Device(open());
      final other = next == 'another server' ? device.elsewhere : device.bob;
      Json unsent(String book, int offset) => {
        ..._saved,
        'bookId': book,
        'placeUnsent': true,
        'place': {'href': 'b', 'offset': offset, 'revision': 2},
      };
      await device.arrive(device.ann);
      await device.use(device.ann);
      await device.books(device.ann).keep(unsent('quay', 7));
      await device.leave();
      await device.arrive(other);
      expectNothing(await device.look(other));
      expect(device.files.contents, isEmpty);
      expect(await device.places(device.ann), [('quay', 'b', 7)]);
      expect(await device.places(other), isEmpty);

      await device.books(other).keep(unsent('pier', 9));
      expect((await device.look(other)).books, ['pier']);
      await device.leave();
      await device.arrive(device.ann);
      expect((await device.look(device.ann)).books, isEmpty);
      expect(await device.places(device.ann), [('quay', 'b', 7)]);
      expect(await device.places(other), [('pier', 'b', 9)]);
    });
  }

  for (final waiting in [false, true]) {
    for (final listed in [false, true]) {
      test('an older version’s books stay with their reader only '
          '(place ${waiting ? 'waiting' : 'sent'}, '
          '${listed ? 'listed' : 'not listed'})', () async {
        for (final same in [true, false]) {
          final device = Device(open());
          put('notes.lastReader', device.ann);
          put(
            'saved.books',
            jsonEncode([
              {
                'bookId': 'harbor',
                'title': 'The Harbor',
                'editionId': 'new',
                'savedAt': 1,
                'bytes': 1,
                if (waiting && listed) 'placeUnsent': true,
              },
            ]),
          );
          if (listed) put('saved.placesListed', '1');
          device.files.contents['book-harbor'] = jsonEncode({
            ..._saved,
            if (waiting) 'placeUnsent': true,
            if (waiting) 'place': {'href': 'b', 'offset': 7, 'revision': 2},
          });
          if (!same) {
            await device.arrive(device.bob);
            expectNothing(await device.look(device.bob));
            await device.leave();
          }
          await device.arrive(device.ann);
          expect(
            (await device.look(device.ann)).books,
            (same ? waiting || !listed : waiting && listed)
                ? ['harbor']
                : isEmpty,
          );
          await device.leave();
          await device.arrive(device.ann);
          expect(
            (await device.look(device.ann)).books,
            (same ? waiting || !listed : waiting && listed)
                ? ['harbor']
                : isEmpty,
          );
          reset();
        }
      });
    }
  }

  test('books nobody can be named for are dropped', () async {
    final device = Device(open());
    const entry = {
      'bookId': 'quay',
      'title': 'The Quay',
      'editionId': 'new',
      'savedAt': 1,
      'bytes': 1,
      'placeUnsent': true,
    };
    put('saved.books', jsonEncode([entry]));
    device.files.contents['book-quay'] = '{}';
    await device.arrive(device.bob);
    expectNothing(await device.look(device.bob));
    expect(device.files.contents, isEmpty);
    await device.use(device.bob);
    expect((await device.look(device.bob)).books, ['harbor']);
  });

  test('chats kept without a name are dropped', () async {
    final device = Device(open());
    put('chat.drafts', '{"a":{"text":"Whose?"}}');
    put('chat.place', 'a');
    put('chat.unread', '["a"]');
    await device.arrive(device.ann);
    expectNothing(await device.look(device.ann));
    await device.store.access(['chat.drafts', 'chat.place', 'chat.unread'], (
      kept,
    ) {
      expect(kept.values.nonNulls, isEmpty);
    });
  });
}
