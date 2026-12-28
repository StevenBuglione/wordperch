import '../domain/note_draft.dart';
import 'offline/latest_rows.dart';
import 'offline/storage.dart';

class NoteDrafts {
  NoteDrafts(QueueStore store, String owner)
    : _kept = LatestRows(store, keyFor(owner), NoteDraft.valid);

  static String keyFor(String owner) => 'notes.drafts.$owner';

  final LatestRows _kept;

  Future<NoteDraft?> find(String? id, {NotePlace? orAt}) async {
    await _kept.refresh();
    final all = [for (final row in _kept.all) ?NoteDraft.fromJson(row)];
    return all.where((it) => it.id == id).firstOrNull ??
        (orAt == null ? null : all.where((it) => it.place == orAt).lastOrNull);
  }

  Future<void> keep(NoteDraft draft) =>
      _kept.put(draft.id, draft.empty ? null : draft.toJson());
  Future<void> drop(String id) => _kept.put(id, null);
}
