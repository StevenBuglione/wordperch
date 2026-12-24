import '../../domain/backup_storage.dart';
import '../i18n/language.dart';
import 'common.dart';

String? _fault(ReaderStrings w, String code) => switch (code) {
  'storage_key_refused' => w.copiesFaultKey,
  'storage_full' => w.copiesFaultFull,
  'storage_busy' => w.copiesFaultBusy,
  'storage_unreachable' => w.copiesFaultUnreachable,
  'storage_changed' => w.copiesFaultChanged,
  'storage_failed' => w.copiesFaultFailed,
  'storage_address_refused' => w.copiesFaultAddress,
  'storage_plugin_needed' => w.copiesFaultPlugin,
  'storage_key_needed' => w.copiesFaultSecret,
  'copy_key_locked' => w.copiesFaultLocked,
  'copy_unreadable' => w.copiesFaultUnreadable,
  'restore_no_space' => w.copiesFaultNoSpace,
  'restore_write_failed' => w.copiesFaultNotWritten,
  'copy_damaged' => w.copiesFaultDamaged,
  'restore_key_not_added' => w.copiesFaultKeyFile,
  'no_copies' => w.copiesFaultNone,
  'copy_newer' => w.copiesFaultNewer,
  'recovery_key_length' => w.copiesFaultLength,
  'recovery_key_letter' => w.copiesFaultLetter,
  'recovery_key_mistyped' => w.copiesFaultMistyped,
  'recovery_key_end_wrong' => w.copiesFaultEnd,
  'restore_interrupted' => w.copiesFaultInterrupted,
  _ => null,
};

String copyRefusal(ReaderStrings w, Object failure) =>
    (failure is ApiFailure ? _fault(w, failure.code) : null) ??
    humanError(failure);

String copyAdvice(ReaderStrings w, CopyTrouble trouble) =>
    _fault(w, trouble.reason) ?? trouble.advice ?? '';
