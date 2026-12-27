import 'dart:typed_data';

import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/network.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/sound_carrier.dart';
import 'package:wordperch_playground/data/offline/sound_files.dart';
import 'package:wordperch_playground/data/offline/sound_keeper.dart';

import '../queue_fixture.dart';
import 'audiobook.dart';

class MemorySounds implements SoundFiles {
  final kept = <String, Uint8List>{};
  bool full = false;
  void _room() {
    if (full) throw StateError('No space left on device');
  }

  @override
  Future<int> length(String recording, String name) async =>
      kept['$recording/$name']?.length ?? 0;
  @override
  Future<Uint8List> read(
    String recording,
    String name,
    int from,
    int count,
  ) async {
    final all = kept['$recording/$name']!;
    return all.sublist(from, (from + count).clamp(from, all.length));
  }

  @override
  Future<void> add(
    String recording,
    String name,
    int from,
    Uint8List bytes,
  ) async {
    _room();
    kept['$recording/$name'] = Uint8List.fromList([
      ...?kept['$recording/$name']?.take(from),
      ...bytes,
    ]);
  }

  @override
  Future<void> put(String recording, String name, Uint8List bytes) async =>
      kept['$recording/$name'] = bytes;
  @override
  Future<void> remove(String recording, [String? name]) async =>
      kept.removeWhere(
        (key, _) => name == null
            ? key.startsWith('$recording/')
            : key == '$recording/$name',
      );
}

class FakeNetwork implements Network {
  bool free = true;
  void Function()? changed;
  @override
  Future<bool> unmetered() async => free;
  @override
  void Function() listen(void Function() heard) {
    changed = heard;
    return () => changed = null;
  }
}

class NoBooks implements BookFiles {
  @override
  Future<String?> read(String name) async => null;
  @override
  Future<void> put(String name, String contents) async {}
  @override
  Future<void> remove(String name) async {}
}

final heardBook = CatalogBook.fromJson({
  'id': 'book-1',
  'title': 'The Night Ferry',
  'author': 'Mara Ellison',
  'library': 'folder-1',
  'recording': {
    'id': 'night-ferry',
    'alone': true,
    'playable': true,
    'latest': false,
  },
});

class ListeningPhone {
  ListeningPhone(
    this.server, {
    MemoryStore? store,
    SoundFiles? sounds,
    this.carrier,
    this.reader = 'alice',
  }) : store = store ?? MemoryStore(),
       sounds = sounds ?? MemorySounds() {
    this.store.data['notes.lastReader'] = reader;
  }
  final AudiobookServer server;
  final MemoryStore store;
  final SoundFiles sounds;
  final SoundCarrier? carrier;
  final String reader;
  bool gone = false;
  final network = FakeNetwork();
  late final Downloads downloads = _made();
  SoundKeeper get keeper => downloads.keeper!;

  Downloads _made() {
    final made = Downloads(
      SavedBooks(store, NoBooks(), reader),
      server.api,
      reader,
      allowed: true,
      network: network,
      sounds: sounds,
    );
    final shelf = made.keeper!;
    made.keeper = SoundKeeper(
      shelf.kept,
      shelf.shelf,
      network,
      piece: 400,
      waits: const [1],
      carrier: carrier,
    );
    return made;
  }

  Future<void> keep({bool metered = false}) async => keeper.keep(
    heardBook,
    await downloads.recordings.details('night-ferry'),
    metered: metered,
  );
}
