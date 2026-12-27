import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/audiobooks.dart';
import 'package:wordperch_playground/domain/recording.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';

import 'support/audiobook.dart';
import 'support/kept_sound.dart';

const _id = 'night-ferry';

Future<(RecordedBook, Ear)> _open(AudiobookShelf shelf) async {
  final ear = Ear();
  final book = await RecordedBook.open(
    shelf,
    _id,
    await plainSettings(),
    output: ear,
  );
  return (book, ear);
}

RecordedPlace _at(AudiobookServer server) =>
    (part: server.place!['part'] as int, at: server.place!['atMs'] as int);

void main() {
  void listens(
    String what,
    Future<void> Function(WidgetTester t, AudiobookServer server) check, {
    int? began = 0,
  }) => testWidgets(what, (t) async {
    final server = AudiobookServer()
      ..elsewhere(0, 20000)
      ..began = began;
    await check(t, server);
    await t.pump(const Duration(seconds: 10));
  });

  Future<void> hear(
    WidgetTester t,
    RecordedBook book,
    Ear ear,
    double to,
  ) async {
    if (!book.playing) book.toggle();
    await t.pump();
    ear
      ..hear(book.here.at / 1000)
      ..hear(to);
    await t.pump();
  }

  Future<ListeningPhone> kept(WidgetTester t, AudiobookServer server) async {
    final phone = ListeningPhone(server);
    addTearDown(phone.downloads.dispose);
    await phone.keep();
    await t.pumpAndSettle();
    return phone;
  }

  Future<void> away(
    WidgetTester t,
    AudiobookServer server,
    ListeningPhone phone,
    double to,
  ) async {
    server.away = true;
    final (book, ear) = await _open(phone.downloads.recordings);
    await hear(t, book, ear, to);
    await book.save();
    book.dispose();
    await t.pump();
    server.away = false;
  }

  listens('a device left in the middle keeps the new reading and offers it', (
    t,
    server,
  ) async {
    final (book, ear) = await _open(server.shelf);
    server.startAgain();
    await hear(t, book, ear, 30);
    expect(await book.save(), isFalse);
    expect(_at(server), Recording.beginning);
    expect((book.elsewhere!.begun, book.elsewhere!.chapter), (true, 0));
    await book.goThere();
    expect((book.here, book.elsewhere), (Recording.beginning, null));
    await hear(t, book, ear, 5);
    expect(await book.save(), isTrue);
    expect(_at(server), (part: 0, at: 5000));
    book.dispose();
  });

  listens('staying takes the earlier place into the new reading', (
    t,
    server,
  ) async {
    final (book, ear) = await _open(server.shelf);
    server.startAgain();
    await hear(t, book, ear, 30);
    expect(await book.save(), isFalse);
    book.stayHere();
    await t.pump();
    expect((_at(server), server.began), ((part: 0, at: 30000), 2));
    expect(book.elsewhere, isNull);
    book.dispose();
  });

  listens('Start over leaves nothing to go back to but the beginning', (
    t,
    server,
  ) async {
    final (book, ear) = await _open(server.shelf);
    server.startOver();
    await hear(t, book, ear, 30);
    expect(await book.save(), isFalse);
    expect(server.place, isNull);
    expect((book.elsewhere!.begun, book.elsewhere!.at), (true, null));
    await book.goThere();
    expect(book.here, Recording.beginning);
    await hear(t, book, ear, 4);
    expect(await book.save(), isTrue);
    expect((server.place!['atMs'], server.place!['revision']), (4000, 2));
    book.dispose();
  });

  listens('playing again from the end begins a new reading at once', (
    t,
    server,
  ) async {
    server.elsewhere(1, 40000);
    final (book, _) = await _open(server.shelf);
    book.toggle();
    await t.pump();
    expect((_at(server), server.began), (Recording.beginning, 3));
    expect(server.saves.single.headers['WordPerch-New-Reading'], 'true');
    book.dispose();
    await t.pump();
    expect(server.began, 3, reason: 'only its first place begins it');
  });

  listens('Listen Again from the middle begins one too', (t, server) async {
    final (book, ear) = await _open(server.shelf);
    await book.startAgain();
    await t.pump();
    expect((_at(server), server.began), (Recording.beginning, 2));
    await hear(t, book, ear, 3);
    expect(await book.save(), isTrue);
    expect((server.place!['atMs'], server.began), (3000, 2));
    book.dispose();
  });

  listens('a place heard away in the earlier reading waits for an answer', (
    t,
    server,
  ) async {
    final phone = await kept(t, server);
    await away(t, server, phone, 45);
    server.startAgain(at: 1000);
    for (var look = 0; look < 2; look++) {
      expect(await phone.downloads.sendPlaces(), 0);
      expect(_at(server), (part: 0, at: 1000));
    }
    final (book, _) = await _open(phone.downloads.recordings);
    expect((book.here, book.elsewhere!.begun), ((part: 0, at: 45000), true));
    await book.goThere();
    expect(book.here, (part: 0, at: 1000));
    expect((await phone.keeper.kept.whole(_id))!.waiting, isFalse);
    book.dispose();
    await t.pump();
    expect(_at(server), (part: 0, at: 1000));
  });

  listens('a recording started again away begins when it is sent', (
    t,
    server,
  ) async {
    server.elsewhere(1, 40000);
    final phone = await kept(t, server);
    await away(t, server, phone, 7);
    server.elsewhere(1, 39000);
    expect(await phone.downloads.sendPlaces(), 1);
    expect((_at(server), server.began), ((part: 0, at: 7000), 4));
    final now = (await phone.keeper.kept.whole(_id))!;
    expect((now.waiting, now.reading), (false, (known: 4, begins: false)));
  });

  listens('a place left behind waits too, and answers when it opens', (
    t,
    server,
  ) async {
    final phone = await kept(t, server);
    await away(t, server, phone, 45);
    server.refusal = 'book_not_found';
    await phone.downloads.reached();
    expect(await phone.keeper.kept.all(), isEmpty);
    server
      ..refusal = null
      ..startAgain();
    expect(await phone.downloads.sendPlaces(), 0);
    final (book, _) = await _open(phone.downloads.recordings);
    expect((book.here, book.elsewhere!.begun), ((part: 0, at: 45000), true));
    book.stayHere();
    await t.pump();
    expect(_at(server), (part: 0, at: 45000));
    expect(await phone.keeper.shelf.earlier(book.book), isNull);
    book.dispose();
  });

  listens('a place kept before the app knew of readings is asked about', (
    t,
    server,
  ) async {
    final phone = await kept(t, server);
    await phone.keeper.kept.stay(_id, (part: 0, at: 45000), 1);
    server.startAgain();
    expect(await phone.downloads.sendPlaces(), 0);
    expect(_at(server), Recording.beginning);
  });

  listens('an older server is asked as before', began: null, (t, server) async {
    final (book, ear) = await _open(server.shelf);
    server.elsewhere(0, 1000);
    await hear(t, book, ear, 30);
    expect(await book.save(), isTrue);
    expect(_at(server), (part: 0, at: 30000));
    expect(
      server.saves.every(
        (save) => !save.headers.containsKey('WordPerch-Reading-Began'),
      ),
      isTrue,
    );
    book.dispose();
  });

  listens('an end heard away gets its own day, once', (t, server) async {
    final phone = await kept(t, server);
    server.away = true;
    await phone.downloads.finishes.keep(
      'book-1',
      over: true,
      at: DateTime.utc(2026, 5, 4, 21),
    );
    await phone.downloads.finishes.keep('book-1', over: false);
    await phone.downloads.sendPlaces();
    expect(server.marked, isEmpty);
    server.away = false;
    await phone.downloads.sendPlaces();
    await phone.downloads.sendPlaces();
    expect(server.marked, [
      (at: '1777928400', finished: true),
      (at: null, finished: false),
    ]);
  });
}
