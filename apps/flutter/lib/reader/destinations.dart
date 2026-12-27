import 'package:material_ui/material_ui.dart';

import '../domain/personalization.dart';
import 'i18n/language.dart';

enum Destination {
  home('home', Icons.home_outlined),
  library('library', Icons.auto_stories_outlined),
  series('series', Icons.auto_awesome_motion_outlined),
  authors('authors', Icons.history_edu_outlined),
  ask('chats', Icons.chat_bubble_outline_rounded),
  notebook('notebook', Icons.edit_note_rounded);

  const Destination(this.id, this.icon);
  final String id;
  final IconData icon;
  String title(ReaderStrings words) => switch (this) {
    Destination.home => words.appTabHome,
    Destination.library => words.appTabLibrary,
    Destination.series => words.appTabSeries,
    Destination.authors => words.appTabAuthors,
    Destination.ask => words.appTabChats,
    Destination.notebook => words.appTabNotes,
  };
  static Destination byId(String id) =>
      values.firstWhere((tab) => tab.id == id);
  static List<Destination> visible(
    Personalization prefs, {
    required bool phone,
    required bool chats,
  }) => prefs.tabs(phone: phone, chats: chats).map(byId).toList();
}
