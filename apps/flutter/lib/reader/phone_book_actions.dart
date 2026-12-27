import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import 'book_labels.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listening/heard_watch.dart';

class PhoneBookActions extends StatelessWidget {
  const PhoneBookActions(
    this.session,
    this.book, {
    required this.read,
    required this.listen,
    this.home = false,
    super.key,
  });

  final LibrarySession session;
  final CatalogBook book;
  final VoidCallback read, listen;
  final bool home;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    if (book.heard case final copy? when copy.playable) {
      return Wrap(
        alignment: WrapAlignment.center,
        runSpacing: 10,
        spacing: 11,
        children: [
          HeardWatch(
            session,
            book,
            (context, playing) => action(
              playing != null
                  ? words.readerPlaybackPause
                  : copy.percent == null
                  ? words.libraryListen
                  : words.libraryBookResume,
              playing != null ? Icons.pause_rounded : Icons.play_arrow_rounded,
              playing?.pause ?? listen,
              primary: true,
              prominent: true,
              size: 50,
            ),
          ),
          if (!copy.alone)
            circle(words.settingsPage, Icons.menu_book, read, size: 50),
        ],
      );
    }
    if (book.recorded) return const SizedBox.shrink();
    return FutureBuilder<ReadingWay>(
      key: ValueKey(book.id),
      future: session.openingWay(book.id),
      builder: (context, state) {
        final mode = state.connectionState == ConnectionState.waiting
            ? session.returningWay(book.id) ?? state.data ?? ReadingWay.page
            : state.data ?? ReadingWay.page;
        final resume = book.percent > 0;
        final (name, icon) = readingAction(words, mode, resume);
        final listening = mode == ReadingWay.listen;
        final caption = listening
            ? name
            : resume
            ? words.libraryBookResume
            : words.libraryStart;
        return Wrap(
          alignment: WrapAlignment.center,
          runSpacing: 10,
          spacing: 11,
          children: [
            action(
              home || displayOf(context).sidePanels
                  ? name
                  : resume
                  ? words.libraryBookResume
                  : words.libraryStart,
              icon,
              read,
              caption: home && !resume ? name : caption,
              primary: true,
              prominent: true,
              size: 50,
            ),
            if (!listening)
              circle(
                words.libraryListen,
                Icons.headphones_outlined,
                listen,
                size: 50,
              ),
          ],
        );
      },
    );
  }
}
