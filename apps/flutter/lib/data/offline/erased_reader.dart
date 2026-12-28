import '../chat_drafts.dart';
import '../note_drafts.dart';
import '../note_pins.dart';
import '../notebook/page_store.dart';
import '../unread_chats.dart';
import '../unsent_words.dart';
import 'left_places.dart';
import 'storage.dart';
import 'watched_store.dart';

Future<void> eraseReader(QueueStore store, String owner) async {
  final pages = PageStore(store, owner);
  for (final id in await pages.unsent()) {
    await pages.clear(id);
  }
  final keys = [
    ...ChatDrafts.keysFor(owner),
    UnreadChats.keyFor(owner),
    NoteDrafts.keyFor(owner),
    UnsentWords.keyFor(owner),
    'notes.waiting.$owner',
    'cards.waiting.$owner',
    LeftPlaces.keyFor(owner),
    'places.left.heard.$owner',
    'places.left.finished.$owner',
    PageStore.indexFor(owner),
    PageStore.hintFor(owner),
    NotePins.keyFor(owner),
  ];
  try {
    await store.access(keys, (bucket) => forget(bucket, keys));
  } on Object catch (_) {}
  WatchedStore.forgetForGood(owner);
}
