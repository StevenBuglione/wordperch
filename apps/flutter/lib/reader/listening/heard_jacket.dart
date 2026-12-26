import '../../data/catalog.dart';
import '../library_session.dart';
import 'heard_book.dart';

const _pixels = 1080;

CatalogBook heardJacket(LibrarySession session, HeardBook book) {
  final id = 'heard:${book.id}';
  session.lendCover(id, (size) => book.cover(size.width ?? _pixels));
  return CatalogBook.fromJson({
    'id': id,
    'title': book.title,
    'author': book.author,
    'library': '',
  });
}
