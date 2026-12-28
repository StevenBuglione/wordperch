import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/domain/chat_attachment.dart';
import 'package:wordperch_playground/domain/chat_shelf.dart';
import 'package:wordperch_playground/reader/chats/rooms.dart';
import 'package:wordperch_playground/reader/composer/desk.dart';
import 'package:wordperch_playground/reader/library_session.dart';

import 'queue_fixture.dart';

final _server = Uri.parse('http://localhost');
final _owner = ownerKey(_server, 'r', display: false);
final _drafts = 'chat.drafts.$_owner';

CatalogBook _book(String id) =>
    CatalogBook.fromJson({'id': id, 'title': 'Book $id', 'library': 'l'});

class _Server {
  bool offline = false, refuses = false;
  final live = <String>{};
  final asked = <String>[], removed = <String>[];
  final carried = <List<Object?>>[];
  final readied = <Object?>[];
  bool unready = false;
  Completer<void>? held;
  final threads = <String, Json>{
    for (final id in ['a', 'b']) id: _thread(id),
  };

  static Json _thread(String id, {String? book}) => {
    'id': id,
    'title': 'Chat $id',
    'mode': 'ask',
    'book': ?book,
    'choice': {'account': 'claude', 'model': 'opus'},
    'createdAt': 1,
    'updatedAt': 1,
  };

  http.Response _reply(Object body, [int status = 200]) => http.Response(
    jsonEncode(body),
    status,
    headers: {'content-type': 'application/json'},
  );

  Future<http.Response> call(http.Request request) async {
    if (offline) throw http.ClientException('offline');
    final path = request.url.path.replaceFirst('/api/v2/', '');
    if (path == 'me/ai/models') {
      return _reply({
        'accounts': [
          {
            'id': 'claude',
            'label': 'Claude',
            'provider': 'anthropic',
            'monogram': 'C',
            'costLine': '',
            'privacyLine': '',
            'models': [
              for (final id in ['opus', 'haiku'])
                {
                  'id': id,
                  'label': id,
                  'description': '',
                  'reasoning': true,
                  'tools': true,
                  'vision': true,
                },
            ],
          },
        ],
        'defaults': {
          'ask': {'account': 'claude', 'model': 'opus'},
        },
        'favorites': <Json>[],
        'recent': <Json>[],
      });
    }
    if (path == 'me/ai/ready') {
      readied.add(jsonDecode(request.body));
      return unready
          ? _reply({'code': 'unavailable'}, 503)
          : http.Response('', 204);
    }
    if (path == 'me/ai/threads' && request.method == 'GET') {
      return _reply({'threads': threads.values.toList()});
    }
    if (request.method == 'DELETE') {
      removed.add(path);
      return _reply(<String, Object?>{});
    }
    if (path == 'me/ai/threads') {
      if (refuses) return _reply({'code': 'unavailable'}, 503);
      final body = jsonDecode(request.body) as Json;
      return _reply(
        threads['new'] = _thread('new', book: body['book'] as String?),
        201,
      );
    }
    if (path.startsWith('me/ai/threads/')) {
      final id = path.split('/')[3];
      if (path.endsWith('/messages')) {
        final body = jsonDecode(request.body) as Json;
        asked.add('$id: ${body['text']}');
        carried.add(body['context'] as List);
        return _reply({
          'message': _message(id, asked.length, body['text'] as String),
          'thread': _shown(id),
        });
      }
      await held?.future;
      return _reply({
        'thread': _shown(id),
        'messages': [_message(id, 0, 'Hello')],
      });
    }
    return _reply({'code': 'not_found'}, 404);
  }

  Json _shown(String id) => {
    ...threads[id]!,
    if (live.contains(id)) 'liveTask': 'task-$id',
  };

  Json _message(String id, int at, String words) => {
    'id': '$id-$at',
    'thread': id,
    'role': 'reader',
    'createdAt': at,
    'parts': [
      {'type': 'text', 'text': words},
    ],
  };
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late _Server server;
  late MemoryStore store;
  final open = <ChatDesk>[];

  Future<void> rest() => Future<void>.delayed(const Duration(milliseconds: 20));

  Future<ChatDesk> start({
    bool resumes = true,
    CatalogBook? within,
    LibrarySession? beside,
  }) async {
    final api = Api(_server, client: MockClient(server.call));
    final session =
        beside ??
        LibrarySession(
          Access(api, browser: false),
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
      store: store,
      resumes: resumes && within == null,
      within: within,
    );
    open.add(desk);
    await rest();
    return desk;
  }

  void type(ChatDesk desk, String words, [int? cursor]) =>
      desk.draft.value = TextEditingValue(
        text: words,
        selection: TextSelection.collapsed(offset: cursor ?? words.length),
      );

  setUp(() {
    server = _Server();
    store = MemoryStore()
      ..data['notes.lastReader'] = ownerKey(_server, 'r', display: false);
  });

  tearDown(() {
    for (final desk in open) {
      desk.dispose();
    }
    open.clear();
  });

  group('coming back to a chat', () {
    test('finds the words, cursor, passage and place as they were', () async {
      final desk = await start();
      await desk.open('a');
      type(desk, 'Why did she leave?', 3);
      desk
        ..attach(ChatAttachment.quote('The gate was open.', book: 'x'))
        ..rest(312);
      final before = desk.chat.messages;
      desk.startIn(_book('x'));
      expect(desk.draft.text, isEmpty);
      expect(desk.attachments, isEmpty);
      server.offline = true;
      await desk.back('a');
      expect(desk.draft.text, 'Why did she leave?');
      expect(desk.draft.selection.baseOffset, 3);
      expect(desk.attachments.single.body, 'The gate was open.');
      expect(desk.spot, 312);
      expect(desk.chat.thread?['id'], 'a');
      expect(desk.chat.messages, before);
    });

    test('keeps a new chat with its book and model', () async {
      final desk = await start();
      desk.useBook(_book('x'));
      await desk.chat.choose(
        desk.chat.models!.accounts.single.models.firstWhere(
          (m) => m.id.model == 'haiku',
        ),
      );
      type(desk, 'Who built it?');
      await desk.open('a');
      expect(desk.draft.text, isEmpty);
      await desk.back('');
      expect(desk.draft.text, 'Who built it?');
      expect(desk.book?.id, 'x');
      expect(desk.chat.selected?.id.model, 'haiku');
    });

    test('keeps the next question while an answer is written', () async {
      final desk = await start();
      server.live.add('a');
      await desk.open('a');
      expect(desk.answering, isTrue);
      await desk.send(words: 'And then?');
      expect(desk.queue.single.text, 'And then?');
      await desk.open('b');
      expect(desk.queue, isEmpty);
      await desk.back('a');
      expect(desk.answering, isTrue);
      expect(desk.queue.single.text, 'And then?');
      expect(server.asked, isEmpty);
      await desk.open('b');
      server.live.clear();
      await desk.back('a');
      await rest();
      expect(server.asked, ['a: And then?']);
      expect(desk.queue, isEmpty);
    });
  });

  group('getting the account ready', () {
    const claude = {'account': 'claude', 'model': 'opus'};

    test('waits until a composer is on the screen', () async {
      final desk = await start();
      desk.getReady();
      await rest();
      expect(server.readied, isEmpty);
      desk.shown();
      await rest();
      expect(server.readied, [claude]);
      expect(server.asked, isEmpty);
    });

    test('happens once for screens opened within a minute', () async {
      final desk = await start();
      desk
        ..shown()
        ..shown()
        ..hidden();
      await desk.open('a');
      desk.getReady();
      await rest();
      expect(server.readied, [claude]);
    });

    test('stops when the last composer is gone', () async {
      final desk = await start();
      desk
        ..shown()
        ..hidden();
      await rest();
      server.readied.clear();
      desk.getReady();
      await rest();
      expect(server.readied, isEmpty);
    });

    test('that fails leaves the chat as it was', () async {
      server.unready = true;
      final desk = await start();
      desk.shown();
      await rest();
      expect(server.readied, hasLength(1));
      await desk.open('a');
      await desk.send(words: 'Who is at the gate?');
      expect(server.asked, ['a: Who is at the gate?']);
    });
  });

  group('the Chats tab and the chat inside a book', () {
    test('a question sent inside the book is no longer waiting', () async {
      final tab = await start();
      final inside = await start(within: _book('x'), beside: tab.session);
      type(inside, 'Who is at the gate?');
      await rest();
      tab.begin();
      await rest();
      expect(tab.begun.values.single.text, 'Who is at the gate?');
      await inside.send();
      await rest();
      expect(server.asked, ['new: Who is at the gate?']);
      expect(tab.begun, isEmpty);
      expect(tab.draftOf('new'), isNull);
    });

    test('words on show in the tab go when the book sends them', () async {
      server.threads['a']!['book'] = 'x';
      final tab = await start();
      await tab.open('a');
      type(tab, 'Why did she leave?');
      await rest();
      final inside = await start(within: _book('x'), beside: tab.session);
      expect(inside.draft.text, 'Why did she leave?');
      await inside.send();
      await rest();
      expect(server.asked, ['a: Why did she leave?']);
      expect(tab.draft.text, isEmpty);
      tab.rest(40);
      await tab.open('b');
      await rest();
      expect(tab.draftOf('a'), isNull);
      expect(store.data[_drafts] ?? '', isNot(contains('she leave')));
    });

    test('words left behind in the tab go too', () async {
      server.threads['a']!['book'] = 'x';
      final tab = await start();
      await tab.open('a');
      type(tab, 'Why did she leave?');
      await tab.open('b');
      await rest();
      final inside = await start(within: _book('x'), beside: tab.session);
      await inside.send();
      await rest();
      await tab.back('a');
      expect(tab.draft.text, isEmpty);
    });

    test('words changed inside the book are the ones the tab has', () async {
      server.threads['a']!['book'] = 'x';
      final tab = await start();
      await tab.open('a');
      type(tab, 'Why');
      await rest();
      final inside = await start(within: _book('x'), beside: tab.session);
      type(inside, 'Why did she leave?');
      await rest();
      expect(tab.draft.text, 'Why did she leave?');
      type(tab, 'Where did she go?');
      await rest();
      expect(inside.draft.text, 'Where did she go?');
    });
  });

  group('every other way out', () {
    test('words are stored without waiting', () async {
      final desk = await start();
      await desk.open('a');
      type(desk, 'Half a thou');
      await Future<void>.delayed(Duration.zero);
      expect(store.data[_drafts], contains('Half a thou'));
    });

    test('each chat keeps its own words', () async {
      final desk = await start();
      type(desk, 'for a new chat');
      await desk.open('a');
      type(desk, 'for a');
      await desk.open('b');
      type(desk, 'for b');
      desk.startIn(_book('x'));
      type(desk, 'for the book');
      await desk.open('a');
      expect(desk.draft.text, 'for a');
      await desk.open('b');
      expect(desk.draft.text, 'for b');
      expect(desk.draftOf('a')?.line, 'for a');
      expect(desk.draftOf('')?.line, 'for a new chat');
      desk.startIn(_book('x'));
      expect(desk.draft.text, 'for the book');
    });

    test('reopening the app returns to the chat and its draft', () async {
      final first = await start();
      await first.open('a');
      type(first, 'Still thinking', 5);
      first.attach(ChatAttachment.quote('The gate was open.', book: 'x'));
      await rest();
      final again = await start();
      expect(again.chat.thread?['id'], 'a');
      expect(again.draft.text, 'Still thinking');
      expect(again.draft.selection.baseOffset, 5);
      expect(again.attachments.single.body, 'The gate was open.');
    });

    test(
      'a chat asked for while the last one loads is the one shown',
      () async {
        final first = await start();
        await first.open('a');
        type(first, 'Still thinking');
        await rest();

        server.held = Completer<void>();
        final again = await start();
        expect(again.opens, isTrue);
        final chosen = again.open('b');
        server.held!.complete();
        await chosen;
        expect(again.chat.thread?['id'], 'b');
        expect(again.draftOf('a')?.line, 'Still thinking');

        server.held = Completer<void>();
        final book = await start();
        final free = book.opened.then((_) => book.startIn(_book('x')));
        server.held!.complete();
        await free;
        await rest();
        expect(book.chat.thread, isNull);
        expect(book.book?.id, 'x');
      },
    );

    test('reopening offline waits for the chat and loses nothing', () async {
      final first = await start();
      await first.open('a');
      type(first, 'Still thinking');
      await rest();
      server.offline = true;
      final again = await start()
        ..reachable = false;
      expect(again.draftOf('a')?.line, 'Still thinking');
      server.offline = false;
      again.reachable = true;
      await rest();
      expect(again.chat.thread?['id'], 'a');
      expect(again.draft.text, 'Still thinking');
    });

    test('a chat opened elsewhere does not move the place', () async {
      final main = await start();
      await main.open('a');
      await rest();
      final side = await start(resumes: false);
      await side.open('b');
      type(side, 'on the side');
      await rest();
      expect(store.data['chat.place.$_owner'], 'a');
      expect(store.data[_drafts], contains('on the side'));
    });

    test('sending or clearing ends the draft', () async {
      final desk = await start();
      await desk.open('a');
      type(desk, 'Ask this');
      expect(desk.draftOf('a')?.line, 'Ask this');
      await desk.send();
      expect(desk.draftOf('a'), isNull);
      type(desk, 'Then this');
      desk.clear();
      await rest();
      expect(store.data[_drafts] ?? '', isNot(contains('this')));
    });
  });

  group('an unsent new chat', () {
    Future<ChatRooms> shelf(ChatDesk desk) async {
      final rooms = ChatRooms(desk);
      addTearDown(rooms.dispose);
      await rooms.load();
      return rooms;
    }

    test('shows at the top of its book and opens as it was left', () async {
      final desk = await start();
      final rooms = await shelf(desk);
      desk.begin(_book('x'));
      type(desk, 'Is he lying?');
      rooms.depart();
      expect(rooms.chats!.where((chat) => chat.begun), hasLength(1));
      await desk.open('a');
      rooms.depart();
      final row = rooms.chats!.first;
      expect(row.begun, isTrue);
      expect(row.draft, 'Is he lying?');
      expect(row.books.single.id, 'x');
      expect(chatGroupsByBook(rooms.chats!).first.chats.first.id, row.id);
      await rooms.open(row);
      expect(desk.draft.text, 'Is he lying?');
      expect(desk.book?.id, 'x');
    });

    test('shows in its book, except the one being written there', () async {
      final desk = await start();
      final rooms = await shelf(desk);
      desk.begin(_book('x'));
      type(desk, 'From outside');
      desk.startIn(_book('x'));
      type(desk, 'From the book');
      await desk.open('a');
      rooms.depart();
      expect(rooms.chats!.where((chat) => chat.begun), hasLength(2));
      final inside = rooms.chatsIn(const BookRoom('x', 'Book x'))!;
      expect(inside.where((chat) => chat.begun).single.draft, 'From outside');
    });

    test('is deleted for good only after undo has passed', () async {
      final desk = await start();
      final rooms = await shelf(desk);
      type(desk, 'Never mind');
      await desk.open('a');
      rooms
        ..depart()
        ..remove(rooms.chats!.first);
      expect(rooms.chats!.where((chat) => chat.begun), isEmpty);
      rooms.undo();
      expect(rooms.chats!.first.draft, 'Never mind');
      rooms.remove(rooms.chats!.first);
      await rooms.finish();
      desk.fresh();
      expect(desk.draft.text, isEmpty);
      expect(server.removed, isEmpty);
    });

    test('keeps the time it was last written', () async {
      final desk = await start();
      type(desk, 'Yesterday');
      final written = desk.begun['']!.at;
      expect(written, isNotNull);
      await rest();
      await desk.open('a');
      await desk.back('');
      expect(desk.begun['']!.at, written);
      type(desk, 'Yesterday and today');
      expect(desk.begun['']!.at, greaterThan(written!));
    });
  });

  group('the pencil', () {
    test(
      'returns to unsent words, then a new chat, then a blank one',
      () async {
        final desk = await start();
        final rooms = ChatRooms(desk);
        addTearDown(rooms.dispose);
        await rooms.load();
        desk.begin(_book('x'));
        type(desk, 'A new question');
        await desk.open('a');
        type(desk, 'A reply');
        rooms
          ..depart()
          ..write();
        expect(desk.place, 'a');
        expect(desk.draft.text, 'A reply');
        desk.clear();
        rooms
          ..depart()
          ..write();
        await rest();
        expect(desk.draft.text, 'A new question');
        desk.clear();
        await desk.open('a');
        rooms
          ..depart()
          ..write();
        expect(desk.chat.thread, isNull);
        expect(desk.draft.text, isEmpty);
      },
    );

    test('leaves a chat that is waiting to be deleted alone', () async {
      final desk = await start();
      final rooms = ChatRooms(desk);
      addTearDown(rooms.dispose);
      await rooms.load();
      await desk.open('a');
      type(desk, 'Going');
      rooms
        ..depart()
        ..remove(rooms.chats!.firstWhere((chat) => chat.id == 'a'))
        ..write();
      expect(desk.chat.thread, isNull);
      expect(desk.draft.text, isEmpty);
    });

    test('opens the unsent new chat it would have wiped', () async {
      final desk = await start();
      type(desk, 'Not sent');
      await desk.open('a');
      desk.fresh();
      expect(desk.draft.text, 'Not sent');
      desk.fresh();
      expect(desk.draft.text, 'Not sent');
    });

    test('opens one begun in a book', () async {
      final desk = await start();
      desk.startIn(_book('x'));
      type(desk, 'About this book');
      await desk.open('a');
      desk.fresh();
      expect(desk.draft.text, 'About this book');
      expect(desk.book?.id, 'x');
    });

    test('opens one from before the app was closed', () async {
      final first = await start();
      type(first, 'From yesterday');
      await first.open('a');
      await rest();
      final again = await start();
      expect(again.chat.thread?['id'], 'a');
      again.fresh();
      await rest();
      expect(again.draft.text, 'From yesterday');
    });

    test('starts clean when nothing is unsent', () async {
      final desk = await start();
      await desk.open('a');
      desk.fresh();
      expect(desk.chat.thread, isNull);
      expect(desk.empty, isTrue);
      expect(desk.waiting, isNull);
    });

    test('a question asked for the reader leaves the unsent one', () async {
      final desk = await start();
      type(desk, 'Mine');
      desk.begin(_book('x'));
      await desk.send(words: 'Explain this');
      await rest();
      expect(server.asked, ['new: Explain this']);
      expect(desk.draftOf('')?.line, 'Mine');
    });

    test('a question that could not be sent is kept', () async {
      final desk = await start();
      server.refuses = true;
      type(desk, 'Lost?');
      await desk.send();
      expect(desk.outgoing?.problem, isNotNull);
      await rest();
      expect(store.data[_drafts], contains('Lost?'));
      await desk.open('a');
      desk.fresh();
      expect(desk.outgoing?.text, 'Lost?');
    });
  });

  group('a chat opened inside a book', () {
    Future<ChatDesk> inBook() => start(within: _book('x'));

    ChatAttachment passage(int chapter) => ChatAttachment.quote(
      'The gate stood open.',
      book: 'x',
      chapter: chapter,
    );

    test('goes on with the latest chat about that book', () async {
      server.threads
        ..['old'] = _Server._thread('old', book: 'x')
        ..['last'] = {..._Server._thread('last', book: 'x'), 'updatedAt': 5}
        ..['other'] = {..._Server._thread('other', book: 'y'), 'updatedAt': 9};
      final desk = await inBook();
      expect(desk.chat.thread?['id'], 'last');
    });

    test('starts one about the book when there is none', () async {
      final desk = await inBook();
      expect(desk.chat.thread, isNull);
      expect(desk.book?.id, 'x');
    });

    test('a new chat stays with the book', () async {
      server.threads['last'] = _Server._thread('last', book: 'x');
      final desk = await inBook();
      desk.fresh();
      await rest();
      expect(desk.chat.thread, isNull);
      expect(desk.book?.id, 'x');
    });

    test('finds the unsent draft the next time', () async {
      final first = await inBook();
      type(first, 'Who opened');
      first.attach(passage(3));
      await rest();
      final again = await inBook();
      expect(again.draft.text, 'Who opened');
      expect(again.attachments.single.body, 'The gate stood open.');
    });

    test('finds the draft left in its conversation', () async {
      server.threads['last'] = _Server._thread('last', book: 'x');
      final first = await inBook();
      type(first, 'And then');
      await rest();
      final again = await inBook();
      expect(again.chat.thread?['id'], 'last');
      expect(again.draft.text, 'And then');
    });

    test('a book’s own number is said, never a count of its files', () async {
      CatalogBook read(String? title, int percent) => CatalogBook.fromJson({
        'id': 'x',
        'title': 'Book x',
        'library': 'l',
        'chapter': 9,
        'chapterTitle': ?title,
        'progressPercent': percent,
      });
      final desk = await start(within: read(null, 40));
      expect((desk.chapter, desk.chat.partway), (null, true));
      desk.useBook(read('Chapter 4', 40));
      expect((desk.chapter, desk.chat.partway), (4, true));
      desk.useBook(read(null, 0));
      expect((desk.chapter, desk.chat.partway), (null, false));
      desk.useBook(read(null, 100));
      expect(desk.chat.partway, isFalse);
      desk.chat.reached('x', null);
      expect((desk.chapter, desk.chat.partway), (null, true));
    });

    test('a passage goes along with where it was read', () async {
      final desk = await inBook();
      desk.chat.reached('x', 3);
      desk.attach(passage(3));
      type(desk, 'Who opened it?');
      await desk.send();
      expect(server.asked, ['new: Who opened it?']);
      expect(server.carried.single, [
        {
          'kind': 'book',
          'book': 'x',
          'label': 'Book x · up to Chapter 3',
          'upToChapter': 3,
        },
        {
          'kind': 'selection',
          'label': 'Selected passage',
          'book': 'x',
          'upToChapter': 3,
          'quote': 'The gate stood open.',
        },
      ]);
    });

    test('explaining a passage leaves the draft alone', () async {
      final desk = await inBook();
      type(desk, 'Half a question');
      await desk.send(action: ChatAction.explain, about: [passage(2)]);
      await rest();
      expect(server.asked, ['new: explain']);
      expect(
        server.carried.single.whereType<Json>().map((part) => part['quote']),
        contains('The gate stood open.'),
      );
      expect(desk.draft.text, 'Half a question');
      expect(desk.attachments, isEmpty);
    });

    test('turning pages moves the limit of a chat already going', () async {
      server.threads['last'] = _Server._thread('last', book: 'x');
      final desk = await inBook();
      desk.chat.reached('x', 4);
      expect(desk.chapter, isNull);
      server.threads['last']!['bookTitle'] = 'Book x';
      await desk.chat.load('last', update: true);
      expect(desk.chapter, 4);
      desk.chat.reached('x', 5);
      expect(desk.chapter, 5);
      desk.chat.reached('y', 9);
      expect(desk.chapter, isNull);
    });
  });
}
