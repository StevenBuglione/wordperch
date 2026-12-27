import '../api.dart';
import 'downloads.dart';
import 'kept_item.dart';
import 'kept_recordings.dart';
import 'platform_store.dart';
import 'saved_books.dart';
import 'sound_files.dart';
import 'storage.dart';

class KeptHere {
  const KeptHere._(this._store, this._books, this._recordings, this._stop);
  factory KeptHere(Api api, String reader, Downloads? downloads) {
    final store = downloads?.books.store ?? platformStore();
    if (store == null || api.isDisplay) {
      return KeptHere._(store, null, null, null);
    }
    if (downloads != null) {
      final keeper = downloads.keeper;
      return KeptHere._(store, downloads.books, keeper?.kept, keeper?.stop);
    }
    final owner = ownerKey(api.server, reader, display: false);
    final sounds = deviceSounds();
    final recordings = sounds == null
        ? null
        : KeptRecordings(store, sounds, owner);
    return KeptHere._(
      store,
      SavedBooks(store, platformFiles(), owner),
      recordings,
      recordings?.remove,
    );
  }

  final QueueStore? _store;
  final SavedBooks? _books;
  final KeptRecordings? _recordings;
  final Future<void> Function(String id)? _stop;

  Future<bool> get chosen async {
    try {
      final kept = <KeptItem>[
        ...?await _recordings?.all(),
        ...?await _books?.list(),
      ];
      return kept.any((item) => !item.automatic);
    } on Object catch (_) {
      return false;
    }
  }

  Future<void> leave() async {
    if (_store case final store?) await rememberOwner(store, null);
    try {
      await _books?.leave();
    } on Object catch (_) {}
    try {
      for (final one in [...?await _recordings?.all()]) {
        if (!one.waiting) await _stop!(one.id);
      }
    } on Object catch (_) {}
  }
}
