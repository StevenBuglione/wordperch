import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import 'ask.dart';
import 'components.dart';
import 'composer/hub.dart';
import 'composer/switch.dart';
import 'i18n/language.dart';
import 'library_session.dart';

Widget askingPage(
  BuildContext context,
  LibrarySession session,
  String title, {
  required CatalogBook book,
  String? question,
}) => newChatOn(context)
    ? ChatRoute(
        session,
        book: book,
        question: question,
        askNow: question != null,
      )
    : Subpage(
        title,
        AskPage(
          session,
          book: book,
          question: question,
          askNow: question != null,
        ),
      );

Widget savedChatPage(
  BuildContext context,
  LibrarySession session,
  String thread,
) => newChatOn(context)
    ? ChatRoute(session, thread: thread)
    : Subpage(context.words.appTabAsk, AskPage(session, thread: thread));
