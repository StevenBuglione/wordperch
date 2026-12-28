import '../../domain/filing.dart';
import '../../domain/note_facts.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/study_entry.dart';
import '../i18n/language.dart';

class ShelvedBook {
  ShelvedBook(this.id, this.title, {this.pages = 0});
  final String? id;
  final String title;
  final int pages;
  final sources = <String>{};
  int marked = 0, written = 0;

  String get key => 'book:${id ?? title}';

  List<NoteFacts> notes(NoteCatalog catalog) => [
    for (final note in catalog.filter('', order: NoteOrder.chapter))
      if (sources.contains(note.source)) note,
  ];

  String count(ReaderStrings words) => [
    if (pages == 1) words.pagesOne else if (pages > 1) words.pagesMany(pages),
    if (marked == 1)
      words.couchMarkedOne
    else if (marked > 1)
      words.couchMarkedMany(marked),
    if (written == 1)
      words.thinkingOneNote
    else if (written > 1)
      words.thinkingNotes('$written'),
  ].map((one) => one.replaceAll(' ', '\u00a0')).join('  ·  ');
}

bool _onlyMarked(NoteFacts note) =>
    note.quote.trim().isNotEmpty && noteText(note.body).trim().isEmpty;

List<ShelvedBook> shelvedBooks(NotebookHome? home, NoteCatalog catalog) {
  final books = <ShelvedBook>[];
  final byId = <String, ShelvedBook>{}, byTitle = <String, ShelvedBook>{};
  String same(String title) => title.trim().toLowerCase();
  for (final one in home?.books ?? const <BookNotes>[]) {
    final book = ShelvedBook(one.book, one.title, pages: one.pages);
    books.add(book);
    byId[one.book] = byTitle[same(one.title)] = book;
  }
  final loose = <ShelvedBook>[];
  for (final MapEntry(key: source, value: notes) in catalog.sources.entries) {
    final first = notes.first;
    if (first.book.isEmpty && first.note['bookId'] == null) continue;
    var book = byId[source] ?? byTitle[same(first.book)];
    if (book == null) {
      book = ShelvedBook(first.note['bookId'] as String?, first.book);
      byTitle[same(first.book)] = book;
      loose.add(book);
    }
    final marked = notes.where(_onlyMarked).length;
    book
      ..sources.add(source)
      ..marked += marked
      ..written += notes.length - marked;
  }
  loose.sort((a, b) => titlesInOrder(a.title, b.title));
  return [...books, ...loose];
}
