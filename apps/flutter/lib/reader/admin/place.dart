import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../navigation.dart';

enum OwnerPlace {
  overview(Icons.grid_view_outlined),
  libraries(Icons.library_books_outlined),
  readers(Icons.people_outline),
  identity(Icons.shield_outlined),
  home(Icons.home_outlined),
  intelligence(Icons.auto_awesome_outlined),
  plugins(Icons.extension_outlined),
  jobs(Icons.history),
  keys(Icons.lock_outline),
  feedback(Icons.chat_bubble_outline),
  settings(Icons.settings_outlined);

  const OwnerPlace(this.icon);
  final IconData icon;

  String get path => switch (this) {
    identity => 'sign-in',
    intelligence => 'ai',
    overview => '',
    _ => name,
  };

  static OwnerPlace fromPath(String? value) =>
      values.where((p) => p.path == value || p.name == value).firstOrNull ??
      overview;

  String title(ReaderStrings w) => switch (this) {
    overview => w.adminPlaceOverview,
    libraries => w.adminPlaceLibraries,
    readers => w.adminPlaceReaders,
    identity => w.adminPlaceSignIn,
    home => w.adminPlaceHome,
    intelligence => w.adminPlaceAi,
    plugins => w.adminPlacePlugins,
    jobs => w.adminPlaceJobs,
    keys => w.adminPlaceApiKeys,
    feedback => w.adminPlaceFeedback,
    settings => w.adminPlaceSettings,
  };

  ReaderLocation location(ReaderStrings w) =>
      ReaderLocation(['admin', if (path.isNotEmpty) path], title(w));
}
