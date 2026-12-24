import '../../domain/notebook/block.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../../domain/wire_values.dart' show Json;

typedef Edited = ({PageCard card, String change, List<PageBlock> blocks});
typedef PastChange = ({
  String id,
  bool byReader,
  String? summary,
  int made,
  bool undone,
  bool madePage,
});
typedef Undoing = ({List<String> pages, int kept});
typedef Found = ({List<PageCard> pages, String? next});

abstract interface class PagesRemote {
  Future<NotebookHome> home();
  Future<Found> find({String? words, String? book, String? before});
  Future<Journal> journal(String book, {String? before});
  Future<NotePage> read(String page);
  Future<Edited> create(PageCard card, String operation);
  Future<Edited> edit(String page, Json body);
  Future<String> delete(String page);
  Future<List<PastChange>> history(String page);
  Future<Undoing> undo(String change);
  Future<Json> onePage(String book, String operation);
}
