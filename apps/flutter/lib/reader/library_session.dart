import '../data/offline/platform_store.dart';
import 'dart:async';
import '../data/offline/notes.dart';
import '../data/offline/cards.dart';
import '../data/offline/storage.dart';
import '../data/reading_settings.dart';
import '../data/browse.dart';
import '../data/reader_account.dart';
import '../data/notebook.dart';
import 'package:flutter/material.dart';
import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/notes.dart';

/// Scoped to a single reader. Drop all presentation caches on account changes.
class LibrarySession extends ChangeNotifier {
  LibrarySession(this.access, this.reader);
  void resumePending(void Function(String) notice) {
    final store = platformStore();
    if (store == null) return;
    final owner = ownerKey(api.server, reader.id, display: api.isDisplay);
    unawaited(rememberOwner(store, api.isDisplay ? null : owner));
    if (!api.isDisplay) {
      notes.queue =
          NoteQueue(
              store,
              owner,
              () async => (await Accounts(api).me()).id == reader.id,
              notes.submit,
            )
            ..notice = notice
            ..start();
    }
    notebook.reviews = CardQueue(store, owner, notebook.grade)
      ..notice = notice
      ..start();
  }

  final Access access;
  final ReaderIdentity reader;
  Api get api => access.api;
  late final account = ReaderAccount(api);
  late final browse = Browse(api);
  late final catalog = Catalog(api);
  late final notebook = Notebook(notes);
  late final notes = Annotations(api, reader.id);
  final _covers = <String, Future<MemoryImage?>>{};
  late Future<Discovery> home = Discovery.load(api);
  late Future<bool> admin = access.owner().then((v) => v != null);
  bool _disposed = false;
  final _ways = <String, Future<ReadingWay>>{};
  Future<ReadingWay> openingWay(String id) => _ways[id] ??=
      ReadingSettings.open(id, reader: reader.id).then((s) => s.way);
  Future<MemoryImage?> cover(String id) {
    final found = _covers.remove(id);
    if (_covers.length >= 36) _covers.remove(_covers.keys.first);
    return _covers[id] = found ?? _load(id);
  }

  Future<MemoryImage?> _load(String id) async {
    try {
      final bytes = await catalog.cover(id);
      return bytes == null || bytes.isEmpty ? null : MemoryImage(bytes);
    } on ApiFailure {
      return null;
    }
  }

  void refresh() {
    if (_disposed) return;
    _ways.clear();
    home = Discovery.load(api);
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    notebook.reviews?.dispose();
    notes.queue?.dispose();
    _covers.clear();
    super.dispose();
  }
}
