import '../../data/access.dart';
import '../../data/api.dart';
import '../../data/setup.dart';
import '../../data/setup_steps.dart';
import '../../domain/chosen_files.dart';
import '../../domain/setup_plan.dart';
import '../components.dart';
import '../i18n/language.dart';

String setupProblem(ReaderStrings w, Object failure) => switch (failure) {
  OwnerRefused(:final entry) => switch (entry) {
    OwnerEntry.refused => w.ownerCodeWrong,
    OwnerEntry.unissued => w.ownerCodeNone,
    OwnerEntry.limited => w.ownerCodeLimit,
    OwnerEntry.malformed || OwnerEntry.entered => w.ownerCodeShape,
  },
  FilesRefused(:final names) => w.setupPhoneFilesRefused(
    names.length == 1
        ? names.single
        : w.setupPhoneFiles(names.length, names.length),
  ),
  SetupRefusal.name => w.setupPhoneNameRule,
  SetupRefusal.password => w.setupPhonePasswordShort,
  ServerKeyMissing(:final lost) =>
    lost ? w.setupPhoneLostKey : w.setupPhoneNoKey,
  ApiFailure(code: 'installation_key_required') => w.setupPhoneNoKey,
  ApiFailure(code: 'kavita_admin_required') => w.setupPhoneKavitaAdmin,
  ApiFailure(code: 'invalid_kavita_origin') => w.setupKavitaFormat,
  ApiFailure(code: 'invalid_library_configuration') => w.setupKavitaFormat,
  ApiFailure(code: 'upstream_version') => w.setupKavitaTooOld,
  ApiFailure(code: 'upstream_unavailable') => w.setupKavitaUnavailable,
  ApiFailure(code: 'upstream_contract') => w.setupKavitaNotKavita,
  ApiFailure(:final libraryRejected) when libraryRejected =>
    w.setupKavitaKeyRejected,
  ApiFailure(code: 'invalid_account_password') => w.setupPhonePasswordShort,
  ApiFailure(code: 'account_exists') => w.setupPhoneNameTaken,
  ApiFailure(code: 'folder_unavailable') => w.setupPhoneFolderGone,
  _ => humanError(failure),
};
