import '../data/catalog.dart';
import 'i18n/language.dart';

extension BookStanding on ReaderStrings {
  String readSoFar(CatalogBook book) => switch (book) {
    CatalogBook(:final startedIn?) => libraryStartedIn(startedIn),
    CatalogBook(estimate: true) => libraryAboutPercentRead(book.percent),
    _ => libraryPercentRead(book.percent),
  };

  String readSoFarShort(CatalogBook book) => switch (book) {
    CatalogBook(:final startedIn?) => libraryStartedIn(startedIn),
    CatalogBook(estimate: true) => libraryAboutPercent(book.percent),
    _ => readerChapterShare(book.percent),
  };
}
