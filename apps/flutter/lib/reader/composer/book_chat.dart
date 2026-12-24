import 'package:flutter/widgets.dart';

import '../../data/catalog.dart';
import '../chat/reader_pane.dart';
import '../components.dart';
import '../library_session.dart';
import 'hub.dart';
import 'open_book.dart';
import 'switch.dart';

typedef AskHere =
    Future<void> Function({
      String? question,
      PagePassage? passage,
      bool explain,
    });

class BookChat extends InheritedWidget {
  const BookChat(this.ask, {required super.child, super.key});
  final AskHere ask;

  static AskHere? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<BookChat>()?.ask;

  @override
  bool updateShouldNotify(BookChat old) => false;
}

Future<void> askInBook(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  String? question,
  PagePassage? passage,
  int? chapter,
}) async {
  if (!session.reader.canAsk || session.offline) return;
  if (!newChatOn(context)) {
    return askFromReading(context, session, book, question, chapter);
  }
  if (BookChat.of(context) case final ask?) {
    return ask(question: question, passage: passage);
  }
  await showPage<void>(
    context,
    ChatRoute(
      session,
      book: book,
      question: question,
      askNow: question != null,
    ),
    location: ReaderLocation(['ask', book.id], book.title),
  );
}
