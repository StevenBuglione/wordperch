import '../i18n/language.dart';

String pluginMay(ReaderStrings w, String value) => switch (value) {
  'library:read' => w.adminPluginMayLibraryRead,
  'library:provide' => w.adminPluginMayProvide,
  'library:write' => w.adminPluginMayWrite,
  'storage' => w.adminPluginMayStorage,
  'text:read' => w.adminPluginMayTextRead,
  'folders:read' => w.adminPluginMayFolders,
  'network:service' => w.adminPluginMayService,
  'events:book.finished' => w.adminPluginMayFinished,
  'events:chapter.completed' => w.adminPluginMayChapter,
  'events:highlight.created' => w.adminPluginMayHighlight,
  'events:note.created' => w.adminPluginMayNote,
  'events:quiz.completed' => w.adminPluginMayQuiz,
  'events:book.added' => w.adminPluginMayAdded,
  _ when value.startsWith('network:') => w.adminPluginMayNetwork(
    value.substring(8),
  ),
  _ => value,
};
