import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../domain/chat_attachment.dart';
import '../library_session.dart';
import '../live/talk.dart';

typedef AskAbout =
    void Function(CatalogBook? book, String? question, {ChatAttachment? about});

class NotesDoors {
  const NotesDoors({
    required this.session,
    required this.visit,
    required this.ask,
    required this.library,
    this.live,
    this.note,
    this.chat,
  });
  final LibrarySession session;
  final void Function(CatalogBook book, String href, String? quote) visit;
  final AskAbout? ask;
  final void Function() library;
  final LiveTalk? live;
  final void Function(String id)? note, chat;

  Future<CatalogBook?> book(String id) async {
    try {
      final home = await session.home;
      for (final book in [home.featured, ...home.reading, ...home.titles]) {
        if (book?.id == id) return book;
      }
    } on ApiFailure catch (_) {}
    try {
      return CatalogBook.fromJson(
        (await session.catalog.details(id))['book'] as Json,
      );
    } on Object catch (_) {
      return null;
    }
  }

  Future<bool> passage(
    String id,
    String href,
    String? quote, {
    required int? at,
  }) async {
    final found = await book(id);
    if (found == null) return false;
    visit(found, at == null ? href : '$href#$at', quote);
    return true;
  }
}
