import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/reader/again.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'queue_fixture.dart';
import 'support/place_server.dart';
import 'support/two_readers.dart';

class _Reader {
  _Reader(this.server, SavedBooks? kept) {
    downloads = Downloads(
      kept ??
          SavedBooks(
            MemoryStore()..data['notes.lastReader'] = 'ann',
            ShelfFiles(),
            'ann',
          ),
      server.api,
      'ann',
      allowed: false,
    );
  }
  final PlaceServer server;
  late final Downloads downloads;

  Future<ReadingSession> open() => ReadingSession.open(
    server.api,
    'ann',
    'harbor',
    null,
    downloads: downloads,
  );

  Future<void> read(ReadingSession book, int at) async {
    book.seek(at);
    book.changed = true;
    expect(await book.save(), isTrue);
  }

  Future<void> readAgain() async {
    final book = await open();
    await toTheBeginning(book);
    book.dispose();
  }

  Future<bool> get waits => downloads.waits('harbor');
}

void main() {
  for (final kept in [false, true]) {
    void reading(String name, Future<void> Function(_Reader reader) body) =>
        test(
          '$name, ${kept ? 'in a kept book' : 'in a book that is not kept'}',
          () => DeviceStorage({}).isolate(() async {
            TestWidgetsFlutterBinding.ensureInitialized();
            final server = PlaceServer();
            final reader = _Reader(server, kept ? await server.kept() : null);
            await body(reader);
            reader.downloads.dispose();
          }),
        );

    reading('Read Again holds against an old place the silent server still has '
        'to answer', (reader) async {
      final server = reader.server;
      final old = await reader.open();
      final silence = server.unheard = Completer<void>();
      await reader.read(old, 500);
      old.dispose();
      expect(await reader.waits, isTrue);

      await reader.readAgain();
      expect(server.saves, 0);
      silence.complete();
      await pumpEventQueue(times: 200);
      expect(
        await reader.waits,
        isTrue,
        reason: 'the answer about the old place clears only the old place',
      );

      server.unheard = null;
      await reader.downloads.reached();
      expect((server.place, server.began), (('a', 0), server.revision));
      expect(await reader.waits, isFalse);
      final again = await reader.open();
      expect((again.href, again.offset, again.journal.begun), ('a', 0, false));
      again.dispose();
    });

    Future<void> beginUnanswered(_Reader reader) async {
      reader.server.tv(2, 40);
      final book = await reader.open();
      reader.server.unanswered = Completer<void>();
      await toTheBeginning(book);
      expect((reader.server.place, reader.server.began), (('a', 0), 3));
      await reader.read(book, 900);
      book.dispose();
      expect(await reader.waits, isTrue);
      reader.server.unanswered = null;
    }

    reading('a new reading that arrived unanswered goes on as the same one', (
      reader,
    ) async {
      await beginUnanswered(reader);
      await reader.downloads.reached();
      expect((reader.server.place, reader.server.began), (('a', 900), 3));
      expect(await reader.waits, isFalse);
    });

    reading('opening the book finds the unanswered new reading its own', (
      reader,
    ) async {
      await beginUnanswered(reader);
      final book = await reader.open();
      expect((book.href, book.offset), ('a', 900));
      expect(await reader.waits, isFalse);
      expect(reader.server.began, 3);
      book.dispose();
    });

    reading('a TV further on in the unanswered new reading is left alone', (
      reader,
    ) async {
      await beginUnanswered(reader);
      reader.server.tv(1, 40);
      await reader.downloads.reached();
      expect((reader.server.place, reader.server.began), (('b', 40), 3));
      expect(await reader.waits, isFalse);
    });

    reading('a still newer reading begun elsewhere keeps its place', (
      reader,
    ) async {
      await beginUnanswered(reader);
      reader.server
        ..tv(0, 0)
        ..began = reader.server.revision;
      await reader.downloads.reached();
      expect((reader.server.place, reader.server.began), (('a', 0), 4));
      expect(await reader.waits, isTrue, reason: 'the reader is asked');
    });
  }
}
