import '../../../data/catalog.dart';
import '../../../data/last_way.dart';
import '../../../data/reading_settings.dart';
import '../../library_session.dart';

Future<ReadingWay> wayToGoOn(LibrarySession session, CatalogBook book) async {
  final settings = await ReadingSettings.open(
    book.id,
    reader: session.reader.id,
  );
  if (settings.ownWay case final way?) return way;
  final edition = book.edition;
  final elsewhere = edition == null || book.percent == 0 || session.offline
      ? null
      : await lastWayAnywhere(session.api, edition);
  return elsewhere ?? settings.chosenWay ?? ReadingWay.focus;
}

Future<ReadingWay> wayFinishedIn(LibrarySession session, CatalogBook book) =>
    book.heard != null
    ? Future.value(ReadingWay.listen)
    : wayToGoOn(session, book);
