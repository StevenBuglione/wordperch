import '../adding/open.dart' show forgetAddingFiles;
import '../admin_door.dart';
import '../api.dart';
import '../api/calls.g.dart';
import '../api/models.g.dart' show SessionStatus;
import '../diagnostics/reports.dart';
import 'book_files.dart';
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
        final owner = ownerKey(api.server, reader, display: false);
        await DeviceReports.of(api)?.erase(owner);
        await SavedBooks(saved, files(), owner).leave();
        if (sounds() case final heard?) {
          await KeptRecordings(saved, heard, owner).leave();
        }
        await adding();
        await rememberOwner(saved, null);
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
