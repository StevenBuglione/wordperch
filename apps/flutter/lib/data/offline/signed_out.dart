import '../adding/open.dart' show forgetAddingFiles;
import '../admin_door.dart';
import '../api.dart';
import '../api/calls.g.dart';
import '../api/models.g.dart' show SessionStatus;
import '../diagnostics/reports.dart';
import 'book_files.dart';
import 'downloads.dart';
import 'kept_recordings.dart';
import 'platform_store.dart';
import 'saved_books.dart';
import 'sound_files.dart';
import 'storage.dart';

Future<bool> leaveIfSignedOutRemotely(
  Api api, {
  QueueStore? Function() store = platformStore,
  BookFiles Function() files = platformFiles,
  SoundFiles? Function() sounds = deviceSounds,
  AdminDoor? door,
  Future<void> Function() adding = forgetAddingFiles,
}) async {
  if (api.isDisplay) return false;
  final SessionStatus state;
  try {
    state = (await ApiCalls(api).sessionState()).state;
  } on Object catch (_) {
    return false;
  }
  if (state != SessionStatus.signedOutRemotely) return false;
  try {
    if (store() case final saved?) {
      await saved.access(searchKeys, forgetSearches);
      if (await lastReader(saved, api.server) case final reader?) {
        await DeviceReports.of(
          api,
        )?.erase(ownerKey(api.server, reader, display: false));
        await SavedBooks(
          saved,
          files(),
          ownerKey(api.server, reader, display: false),
        ).erase();
        if (sounds() case final heard?) {
          await KeptRecordings(
            saved,
            heard,
            ownerKey(api.server, reader, display: false),
          ).erase();
        }
        await adding();
      }
    }
  } on Object catch (_) {
    return false;
  }
  final admin = door ?? AdminDoor(api);
  await admin.biometrics.forget(admin.secretName);
  await api.forgetRevokedSession();
  return true;
}

Future<void> leaveDevice(Downloads? downloads, {QueueStore? store}) async {
  if (store ?? platformStore() case final saved?) {
    await rememberOwner(saved, null);
  }
  if (downloads == null) return;
  try {
    await downloads.books.leave();
  } on Object catch (_) {}
  final keeper = downloads.keeper;
  if (keeper == null) return;
  try {
    for (final one in await keeper.kept.all()) {
      if (!one.waiting) await keeper.stop(one.id);
    }
  } on Object catch (_) {}
}
