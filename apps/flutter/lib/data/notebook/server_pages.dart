import '../../domain/notebook/block.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../../domain/wire_values.dart' show items;
import '../api.dart';
import 'pages_remote.dart';

class ServerPages implements PagesRemote {
  const ServerPages(this.api, this.reader);
  final Api api;
  final String reader;

  static Edited _edited(Json reply) => (
    card: PageCard(reply['page'] as Json),
    change: (reply['change'] as Json)['id'] as String,
    blocks: items(reply, 'blocks').map(PageBlock.fromJson).toList(),
  );

  @override
  Future<NotebookHome> home() async =>
      NotebookHome.fromJson(await api.get(Operation.readerNotebookHome));

  @override
  Future<Found> find({String? words, String? book, String? before}) async {
    final reply = await api.get(
      Operation.readerNotePages,
      query: {'q': ?words, 'book': ?book, 'before': ?before},
    );
    return (
      pages: [for (final page in items(reply, 'pages')) PageCard(page)],
      next: reply['next'] as String?,
    );
  }

  @override
  Future<Journal> journal(String book, {String? before}) async =>
      Journal.fromJson(
        await api.get(
          Operation.readerBookJournal,
          path: {'book': book},
          query: {'before': ?before},
        ),
      );

  @override
  Future<NotePage> read(String page) async => NotePage.fromJson(
    await api.get(Operation.readerNotePage, path: {'page': page}),
  );

  @override
  Future<Edited> create(PageCard card, String operation) async => _edited(
    await api.get(
      Operation.createNotePage,
      reader: reader,
      body: {
        'operationId': operation,
        'id': card.id,
        'title': card.title,
        'kind': card.kind.name,
        'book': ?card.book,
      },
    ),
  );

  @override
  Future<Edited> edit(String page, Json body) async => _edited(
    await api.get(
      Operation.changeNotePage,
      path: {'page': page},
      reader: reader,
      body: body,
    ),
  );

  @override
  Future<String> delete(String page) async => _edited(
    await api.get(
      Operation.deleteNotePage,
      path: {'page': page},
      reader: reader,
    ),
  ).change;

  @override
  Future<List<PastChange>> history(String page) async => [
    for (final change in items(
      await api.get(Operation.notePageHistory, path: {'page': page}),
      'changes',
    ))
      (
        id: change['id'] as String,
        byReader: change['origin'] == 'reader',
        summary: change['summary'] as String?,
        made: (change['createdAt'] as num?)?.toInt() ?? 0,
        undone: change['undoneAt'] != null,
        madePage: (change['pagesAdded'] as num? ?? 0) > 0,
      ),
  ];

  @override
  Future<Json> onePage(String book, String operation) => api.get(
    Operation.putReaderBookOnOnePage,
    path: {'book': book},
    reader: reader,
    body: {'operationId': operation},
  );

  @override
  Future<Undoing> undo(String change) async {
    final reply = await api.get(
      Operation.undoNotePageChange,
      path: {'change': change},
      reader: reader,
    );
    return (
      pages: [for (final page in items(reply, 'pages')) page['id'] as String],
      kept: items(reply, 'kept').length,
    );
  }
}
