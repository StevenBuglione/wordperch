import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/catalog.dart';
import '../../data/same_books.dart';
import '../chat/phone_sheet.dart';
import '../chat/pick_book.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/heading.dart';
import 'administering.dart';
import 'common.dart';
import 'same_book.dart';

MatchBook _side(CatalogBook book) => MatchBook(
  work: book.id,
  title: book.title,
  library: '',
  writers: [?book.author],
  recording: book.recorded,
);

Future<bool> addToOwnBook(
  BuildContext context,
  LibrarySession session,
  CatalogBook recording,
) async {
  bool fits(CatalogBook book) => book.id != recording.id && !book.recorded;
  final picked = displayOf(context).readerChrome
      ? await showChatSheet<ChatChoice>(
          context,
          context.words.notesChooseBook,
          (scroll) => ChatBookPicker(
            session,
            scroll: scroll,
            start: recording.title,
            fits: fits,
          ),
        )
      : await showPage<ChatChoice>(
          context,
          ChatBookPicker(session, start: recording.title, fits: fits),
        );
  final book = picked?.book;
  if (book == null || !context.mounted) return false;
  final (text, heard) = (_side(book), _side(recording));
  final same = await openPreference<bool>(
    context,
    SameBookPage(session.api, text, heard, asked: false),
  );
  if (same != true || !context.mounted) return false;
  try {
    final done = await administering(
      context,
      AdminDoor(session.api),
      context.words.tidyAddReason,
      () => SameBooks(session.api).decide(text, heard, same: true),
    );
    if (!done.opened) return false;
  } on Object catch (failure) {
    if (context.mounted) toast(context, humanError(failure));
    return false;
  }
  if (context.mounted) toast(context, context.words.tidyBooksJoined);
  return true;
}
