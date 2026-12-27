import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'queue_fixture.dart';
import 'support/place_server.dart';
import 'support/two_readers.dart';

class _Reader {
  final server = PlaceServer();
  final store = MemoryStore()..data['notes.lastReader'] = 'ann';
  late final downloads = Downloads(
    SavedBooks(store, ShelfFiles(), 'ann'),
    server.api,
    'ann',
    allowed: false,
  );

  Future<ReadingSession> open() => ReadingSession.open(
    server.api,
    'ann',
    'harbor',
    null,
    downloads: downloads,
  );

  Future<void> readAway(int at) async {
    final book = await open();
    server.away = true;
    book.seek(at);
    book.changed = true;
    expect(await book.save(), isTrue);
    book.dispose();
  }

  Future<bool> get waits => downloads.waits('harbor');
}

void main() {
  void reading(String name, Future<void> Function(_Reader reader) body) => test(
    name,
    () => DeviceStorage({}).isolate(() async {
      TestWidgetsFlutterBinding.ensureInitialized();
      final reader = _Reader();
      await body(reader);
      reader.downloads.dispose();
    }),
  );

  reading(
    'a place in a book that is not kept here waits after the book closes, '
    'and is sent later',
    (reader) async {
      await reader.readAway(500);
      expect(reader.server.place, ('a', 0));
      expect(await reader.downloads.books.list(), isEmpty);
      expect(await reader.waits, isTrue);
      await reader.downloads.reached();
      expect(await reader.waits, isTrue, reason: 'the server is still away');
      reader.server.away = false;
      await reader.downloads.reached();
      expect(reader.server.place, ('a', 500));
      expect(await reader.waits, isFalse);
      await reader.downloads.reached();
      expect(reader.server.saves, 1);
    },
  );

  reading('opening the book again sends the waiting place first', (
    reader,
  ) async {
    await reader.readAway(700);
    reader.server.away = false;
    final book = await reader.open();
    expect((book.href, book.offset), ('a', 700));
    expect(reader.server.place, ('a', 700));
    expect(await reader.waits, isFalse);
    book.dispose();
  });

  reading('a place saved while the book is still open leaves nothing waiting', (
    reader,
  ) async {
    final book = await reader.open();
    reader.server.away = true;
    book.seek(500);
    book.changed = true;
    expect(await book.save(), isTrue);
    expect(await reader.waits, isTrue);
    reader.server.away = false;
    book.seek(900);
    book.changed = true;
    expect(await book.save(), isTrue);
    expect(reader.server.place, ('a', 900));
    expect(await reader.waits, isFalse);
    book.dispose();
  });

  reading('a place further on, read on another device, is left alone', (
    reader,
  ) async {
    await reader.readAway(500);
    reader.server
      ..tv(2, 40)
      ..away = false;
    await reader.downloads.reached();
    expect(reader.server.place, ('c', 40));
    expect(await reader.waits, isFalse);
  });

  reading(
    'a server that never answers keeps no book open, and loses no place',
    (reader) async {
      final book = await reader.open();
      final silence = reader.server.silence = Completer<void>();
      book.seek(500);
      book.changed = true;
      final closing = Stopwatch()..start();
      expect(await book.save(), isTrue);
      expect(closing.elapsed, lessThan(const Duration(seconds: 5)));
      expect(await reader.waits, isTrue);

      book.seek(900);
      book.changed = true;
      closing.reset();
      expect(await book.save(), isTrue);
      expect(closing.elapsed, lessThan(const Duration(seconds: 1)));
      book.dispose();

      silence.complete();
      await pumpEventQueue();
      expect(await reader.waits, isTrue, reason: 'only the first one arrived');
      await reader.downloads.reached();
      expect(reader.server.place, ('a', 900));
      expect(await reader.waits, isFalse);
    },
  );

  reading('an answer that comes late leaves nothing waiting', (reader) async {
    final book = await reader.open();
    final silence = reader.server.silence = Completer<void>();
    book.seek(500);
    book.changed = true;
    expect(await book.save(), isTrue);
    expect(book.saving.unsent, isTrue);
    silence.complete();
    await pumpEventQueue();
    expect(reader.server.place, ('a', 500));
    expect(await reader.waits, isFalse);
    expect(book.saving.unsent, isFalse);
    book.seek(900);
    book.changed = true;
    expect(await book.save(), isTrue);
    expect(reader.server.place, ('a', 900));
    expect(reader.server.saves, 2);
    book.dispose();
  });
}
