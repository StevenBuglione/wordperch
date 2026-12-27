import 'i18n/language.dart';

String importReport(ReaderStrings w, Map<String, dynamic> data) {
  int count(String key) => data[key] as int? ?? 0;
  String? some(int number, String Function(int, Object?) words) =>
      number > 0 ? words(number, number) : null;
  final added = [
    ?some(count('notes'), w.settingsImportNotes),
    ?some(count('pages'), w.libraryImportPages),
    ?some(count('bookmarks'), w.settingsImportBookmarks),
    ?some(count('places'), w.settingsImportPlaces),
    ?some(count('marks') + count('ratings'), w.settingsImportMarks),
    ?some(count('chapters'), w.settingsImportChapters),
    ?some(count('finishes'), w.settingsImportFinishes),
    if (count('readingTime') > 0) w.settingsImportReadingTime,
    if (count('goals') > 0) w.settingsImportGoals,
    ?some(count('shelves'), w.settingsImportShelves),
    ?some(count('helpers'), w.libraryImportHelpers),
  ];
  final missing = (data['missingBooks'] as List? ?? []).cast<String>();
  final unplaced = (data['unplaced'] as List? ?? []).length;
  return [
    if (added.isEmpty)
      w.settingsImportNothing
    else
      w.settingsImportPutBack(added.join(', ')),
    ?some(count('alreadyHere'), w.settingsImportAlreadyHere),
    ?some(unplaced, w.settingsImportUnplaced),
    if (missing.isNotEmpty)
      w.settingsImportMissingBooks(
        missing.length,
        missing.length,
        missing.take(3).join(', '),
      ),
  ].join(' ');
}
