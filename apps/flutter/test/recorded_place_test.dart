import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/audiobooks.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';

import 'support/audiobook.dart';

Future<void> settle(WidgetTester t) async {
  for (var i = 0; i < 8; i++) {
    await t.pump();
  }
}

void main() {
  test(
    'hearing it again is still sent when an old place was under way',
    () async {
      final under = Completer<void>();
      final server = AudiobookServer()
        ..began = 1
        ..elsewhere(1, 20000)
        ..unheard = under.future;
      await server.shelf.details(server.id);
      final journal = AudiobookJournal(
        server.shelf,
        server.id,
        server.version,
        await server.shelf.place(server.id),
      );
      final old = journal.save((part: 1, at: 30000));
      await pumpEventQueue();
      journal.begin();
      final again = journal.save((part: 0, at: 0));
      under.complete();
      expect((await old, await again), (true, true));
      expect((server.place!['part'], server.place!['atMs']), (0, 0));
      expect(server.began, server.place!['revision']);
      expect((journal.reading.known, journal.reading.begins), (3, false));
    },
  );

  late AudiobookServer server;
  setUp(() => server = AudiobookServer());

  Future<(RecordedBook, Ear)> playing(WidgetTester t) async {
    final (book, ear) = await openRecording(server);
    addTearDown(book.dispose);
    book.toggle();
    await settle(t);
    return (book, ear);
  }

  Future<void> close(WidgetTester t, RecordedBook book) async {
    book.pause();
    await t.pump(const Duration(seconds: 5));
  }

  Json sent() => jsonDecode(server.saves.last.body) as Json;

  testWidgets('It opens where the reader stopped', (t) async {
    server.elsewhere(1, 7000);
    final (book, ear) = await playing(t);
    expect((book.chapterHere, ear.part, ear.at), (2, 1, 7.0));
    await close(t, book);
    expect(server.saves, isEmpty);
  });

  testWidgets('A finished book starts over', (t) async {
    server.elsewhere(1, 40000);
    final (book, ear) = await playing(t);
    expect((book.chapterHere, ear.part, ear.at), (0, 0, 0.0));
    await close(t, book);
  });

  testWidgets('It saves on its own while playing and when paused', (t) async {
    final (book, ear) = await playing(t);
    ear.hear(20);
    await t.pump(RecordedBook.saveEvery);
    expect(server.saves.single.headers['If-None-Match'], '*');
    ear.hear(25);
    await close(t, book);
    expect(server.saves, hasLength(2));
    expect(server.saves.last.headers['If-Match'], '"1"');
    expect(sent()['atMs'], 25000);
    await t.pump(RecordedBook.saveEvery * 2);
    expect(server.saves, hasLength(2));
  });

  testWidgets('A lost reply is asked for again, not saved twice', (t) async {
    final (book, ear) = await playing(t);
    ear.hear(20);
    server.losesReply = true;
    book.pause();
    await settle(t);
    expect(await book.save(), isTrue);
    expect(server.saves, hasLength(2));
    expect(
      server.saves.last.headers['Idempotency-Key'],
      server.saves.first.headers['Idempotency-Key'],
    );
    expect(server.place?['revision'], 1);
    await close(t, book);
  });

  testWidgets('Another device further on is offered, never followed', (
    t,
  ) async {
    final (book, ear) = await playing(t);
    server.elsewhere(1, 20000);
    ear.hear(12);
    expect(await book.save(), isFalse);
    expect(book.elsewhere?.device, 'Living room TV');
    expect(book.elsewhere?.chapter, 2);
    expect((book.playing, ear.part, ear.at), (true, 0, 12.0));
    await t.pump(RecordedBook.saveEvery);
    expect(server.saves, hasLength(1));
    await book.goThere();
    await settle(t);
    expect((book.elsewhere, book.playing), (null, true));
    expect((ear.part, ear.at), (1, 20.0));
    ear.hear(22);
    expect(await book.save(), isTrue);
    expect(sent()['part'], 1);
    await book.goBack();
    await settle(t);
    expect((ear.part, ear.at), (0, 12.0));
    expect((sent()['part'], sent()['atMs']), (0, 12000));
    final saves = server.saves.length;
    await book.goBack();
    expect(server.saves, hasLength(saves));
    await close(t, book);
  });

  testWidgets('Staying keeps this device’s place', (t) async {
    final (book, ear) = await playing(t);
    server.elsewhere(1, 20000, device: null);
    ear.hear(12);
    expect(await book.save(), isFalse);
    expect((book.elsewhere != null, book.elsewhere?.device), (true, null));
    book.stayHere();
    await settle(t);
    expect(book.elsewhere, isNull);
    expect(server.place?['atMs'], 12000);
    await close(t, book);
  });

  testWidgets('A device that was behind is saved over', (t) async {
    final (book, ear) = await playing(t);
    server.elsewhere(0, 1000);
    ear.hear(12);
    expect(await book.save(), isTrue);
    expect((book.elsewhere, server.place?['atMs']), (null, 12000));
    await close(t, book);
  });

  testWidgets('A device left at the end never undoes a new reading', (t) async {
    server.elsewhere(1, 40000);
    final (book, _) = await openRecording(server);
    addTearDown(book.dispose);
    server.elsewhere(0, 5000);
    book.skip(-1);
    expect(await book.save(), isFalse);
    expect(book.elsewhere?.chapter, 0);
    expect(server.place?['atMs'], 5000);
    await book.goThere();
    await settle(t);
    expect(book.here, (part: 0, at: 5000));
    book.skip(1);
    expect(await book.save(), isTrue);
    await close(t, book);
  });

  testWidgets('Coming back to the app looks for a further place', (t) async {
    final (book, _) = await playing(t);
    await close(t, book);
    server.elsewhere(1, 20000);
    for (final state in [
      AppLifecycleState.inactive,
      AppLifecycleState.resumed,
    ]) {
      t.binding.handleAppLifecycleStateChanged(state);
    }
    await settle(t);
    expect(book.elsewhere?.device, 'Living room TV');
    expect(book.chapterHere, 0);
  });

  testWidgets('A changed file list keeps the same file playing', (t) async {
    final (book, ear) = await playing(t);
    ear.hear(12);
    server
      ..version = 'v2'
      ..parts = [file(1000, 60000), file(2000, 40000), file(3000, 5000)]
      ..chapters = [chapter(0, 0), chapter(1, 0), chapter(2, 0)];
    expect(await book.save(), isTrue);
    await settle(t);
    expect((ear.sounds.length, book.playing), (1, true));
    expect(book.chapters, hasLength(3));
    expect((sent()['version'], server.place?['atMs']), ('v2', 12000));
    await close(t, book);
  });

  testWidgets('A look-up that fails after a change doesn’t stop the sound', (
    t,
  ) async {
    final (book, ear) = await playing(t);
    ear.hear(12);
    server
      ..version = 'v2'
      ..hidesDetails = true;
    expect(await book.save(), isTrue);
    await settle(t);
    expect((book.playing, book.error), (true, null));
    server.hidesDetails = false;
    ear.hear(14);
    expect(await book.save(), isTrue);
    await settle(t);
    expect(server.place?['atMs'], 14000);
    await close(t, book);
  });

  testWidgets('A file that moved is loaded from its new position', (t) async {
    final (book, ear) = await playing(t);
    ear.hear(12);
    server
      ..version = 'v2'
      ..parts = [file(500, 9000), file(1000, 60000), file(2000, 40000)]
      ..chapters = [chapter(0, 0), chapter(1, 0), chapter(2, 0)];
    expect(await book.save(), isTrue);
    await settle(t);
    expect((ear.part, ear.at, ear.playing), (1, 12.0, true));
    expect((server.place?['part'], server.place?['atMs']), (1, 12000));
    await close(t, book);
  });

  testWidgets('A file that is gone gives way to the server’s place', (t) async {
    final (book, ear) = await playing(t);
    ear.hear(12);
    await book.save();
    server
      ..version = 'v2'
      ..parts = [file(7000, 90000)]
      ..chapters = [chapter(0, 0)]
      ..elsewhere(0, 0);
    ear.hear(15);
    expect(await book.save(), isTrue);
    await settle(t);
    expect((ear.sounds.length, ear.part, ear.at), (2, 0, 0.0));
    expect(book.timeAt()?.whole, const Duration(seconds: 90));
    await close(t, book);
  });

  testWidgets('A paired TV saves through its own route', (t) async {
    server = AudiobookServer(display: true);
    final (book, ear) = await playing(t);
    ear.hear(12);
    expect(await book.save(), isTrue);
    expect(server.saves.single.url.path, contains('/display/'));
    expect(sent().containsKey('expectedRevision'), isFalse);
    ear.hear(14);
    server.losesReply = true;
    await expectLater(book.save(), throwsA(isA<ApiFailure>()));
    expect(await book.save(), isTrue);
    server.elsewhere(1, 20000, device: 'Phone');
    ear.hear(16);
    expect(await book.save(), isFalse);
    expect(book.elsewhere?.device, 'Phone');
    await close(t, book);
  });
}
