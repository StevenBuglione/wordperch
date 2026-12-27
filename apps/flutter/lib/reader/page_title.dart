import '../data/location.dart';
import 'i18n/language.dart';

String pageTitle(ReaderLocation place, ReaderStrings w) {
  if (place.title.isNotEmpty) return place.title;
  final id = place.id;
  return switch (place.key) {
    'setup' => w.webTitleSetup,
    'signin' => w.webTitleSignIn,
    'admin' => w.settingsServerAdmin,
    'library' => w.settingsLibrary,
    'search' => w.adminSearch,
    'notebook' => w.webTitleNotebook,
    'highlights' => w.settingsHighlights,
    'book' => w.webTitleBook,
    'reader' || 'listen' => w.webTitleReading,
    'finished' => w.webTitleFinished,
    'authors' => w.webTitleAuthors,
    'series' => w.webTitleSeries,
    'shelf' =>
      place.parts.elementAtOrNull(3) ??
          switch (id) {
            'upnext' => w.webTitleUpNext,
            'author' => w.addingFindRecordAuthor,
            'series' => w.webTitleSeries,
            'list' => w.webTitleReadingList,
            _ => w.webTitleShelf,
          },
    'chats' => w.webTitleChats,
    'ask' => w.aiNewChat,
    'remote' => w.webTitleRemote,
    'inbox' => w.appTabInbox,
    'films' => id == 'history' ? w.watchHistory : w.watchFilms,
    'export' => w.webTitleExport,
    'note-suggestions' => w.webTitleSuggestions,
    'place-notes' => w.webTitlePlaceNotes,
    'finish-note' => w.webTitleFinishNote,
    'note-history' => w.webTitleNoteHistory,
    'settings' => switch (id) {
      'fonts' => w.settingsFonts,
      'home' => w.settingsHome,
      _ => w.settingsTitle,
    },
    _ => '',
  };
}

String tabTitle(ReaderLocation place) {
  final w = shownWords;
  final page = pageTitle(place, w);
  return page.isEmpty ? 'WordPerch' : w.webTitle(page);
}
