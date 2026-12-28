import '../../data/catalog.dart';
import '../library_session.dart';

bool canCatchUp(LibrarySession session, CatalogBook book) =>
    !session.offline && book.loan == null && book.percent > 1 && !book.finished;

void openCatchUp(LibrarySession session, CatalogBook book) =>
    session.catchUpOn?.call(book);
