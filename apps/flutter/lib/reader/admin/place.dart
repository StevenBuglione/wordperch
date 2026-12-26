import 'package:material_ui/material_ui.dart';

import '../../domain/owner_place.dart';
import '../i18n/language.dart';
import '../navigation.dart';

export '../../domain/owner_place.dart';

extension OwnerPlaceLook on OwnerPlace {
  IconData get icon => switch (this) {
    OwnerPlace.overview => Icons.grid_view_outlined,
    OwnerPlace.libraries => Icons.library_books_outlined,
    OwnerPlace.readers => Icons.people_outline,
    OwnerPlace.identity => Icons.shield_outlined,
    OwnerPlace.home => Icons.home_outlined,
    OwnerPlace.intelligence => Icons.auto_awesome_outlined,
    OwnerPlace.plugins => Icons.extension_outlined,
    OwnerPlace.jobs => Icons.history,
    OwnerPlace.keys => Icons.lock_outline,
    OwnerPlace.feedback => Icons.chat_bubble_outline,
    OwnerPlace.settings => Icons.settings_outlined,
    OwnerPlace.backups => Icons.cloud_upload_outlined,
    OwnerPlace.problems => Icons.error_outline,
    OwnerPlace.advanced => Icons.tune,
    OwnerPlace.automations => Icons.auto_awesome_outlined,
    OwnerPlace.customPlugins => Icons.extension_outlined,
    OwnerPlace.music => Icons.music_note_outlined,
    OwnerPlace.video => Icons.movie_outlined,
    OwnerPlace.address => Icons.public_rounded,
    OwnerPlace.updates => Icons.refresh,
    OwnerPlace.helpers => Icons.lightbulb_outline,
  };

  String title(ReaderStrings w, {bool phone = false}) => switch (this) {
    OwnerPlace.overview => phone ? w.phoneYourServer : w.adminPlaceOverview,
    OwnerPlace.libraries => w.adminPlaceLibraries,
    OwnerPlace.readers => phone ? w.serverPeople : w.adminPlaceReaders,
    OwnerPlace.identity => phone ? w.serverCompanySignIn : w.adminPlaceSignIn,
    OwnerPlace.home => w.adminPlaceHome,
    OwnerPlace.intelligence => phone ? w.serverAiPrograms : w.adminPlaceAi,
    OwnerPlace.plugins => w.adminPlacePlugins,
    OwnerPlace.jobs => phone ? w.serverActivity : w.adminPlaceJobs,
    OwnerPlace.keys => w.adminPlaceApiKeys,
    OwnerPlace.feedback => phone ? w.serverMessages : w.adminPlaceFeedback,
    OwnerPlace.settings => phone ? w.serverDetails : w.adminPlaceSettings,
    OwnerPlace.backups => w.backupsTitle,
    OwnerPlace.problems => w.diagnosticsProblems,
    OwnerPlace.advanced => w.phoneAdvanced,
    OwnerPlace.automations => w.serverAutomaticTasks,
    OwnerPlace.customPlugins => w.marketCustom,
    OwnerPlace.music => w.musicTitle,
    OwnerPlace.video => w.screenVideo,
    OwnerPlace.address => w.addressTitle,
    OwnerPlace.updates => w.adminUpdates,
    OwnerPlace.helpers => w.helpersTitle,
  };

  ReaderLocation location(ReaderStrings w, {bool phone = false}) =>
      ReaderLocation([
        'admin',
        if (path.isNotEmpty) path,
      ], title(w, phone: phone));
}

bool broadPlace(String? path) => switch (OwnerPlace.fromPath(path)) {
  OwnerPlace.overview ||
  OwnerPlace.readers ||
  OwnerPlace.libraries ||
  OwnerPlace.music ||
  OwnerPlace.plugins ||
  OwnerPlace.backups ||
  OwnerPlace.problems ||
  OwnerPlace.updates => true,
  _ => false,
};
