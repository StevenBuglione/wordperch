import '../domain/note_draft.dart';
import 'offline/storage.dart';

class NoteDrafts {
  NoteDrafts(QueueStore store, String owner)
    : _kept = StoredQueue(store, keyFor(owner), NoteDraft.valid);

  static String keyFor(String owner) => 'notes.drafts.$owner';

  final StoredQueue _kept;
  final _waiting = <String, NoteDraft?>{};
  Future<void>? _writing;
  bool _more = false;

  Iterable<NoteDraft> get _all => [
    for (final row in _kept.items)
      if (!_waiting.containsKey(row['id'])) ?NoteDraft.fromJson(row),
    ..._waiting.values.nonNulls,
  ];

  Future<NoteDraft?> find(String? id, {NotePlace? orAt}) async {
    try {
      await _kept.refresh();
    } on StorageFailure catch (_) {}
    final all = _all;
    return all.where((it) => it.id == id).firstOrNull ??
        (orAt == null ? null : all.where((it) => it.place == orAt).lastOrNull);
  }

  Future<void> keep(NoteDraft draft) =>
      _write(draft.id, draft.empty ? null : draft);
  Future<void> drop(String id) => _write(id, null);

  Future<void> _write(String id, NoteDraft? draft) {
    _waiting
      ..remove(id)
      ..[id] = draft;
    _more = true;
    return _writing ??= _drain().whenComplete(() => _writing = null);
  }

  Future<void> _drain() async {
    while (_more) {
      _more = false;
      final batch = {..._waiting};
      try {
        await _kept.update((rows) {
          rows
            ..removeWhere((row) => batch.containsKey(row['id']))
            ..addAll([
              for (final draft in batch.values.nonNulls) draft.toJson(),
            ]);
        });
      } on StorageFailure catch (_) {
        continue;
      }
      _waiting.removeWhere(
        (id, draft) => batch.containsKey(id) && identical(batch[id], draft),
      );
    }
  }
}
