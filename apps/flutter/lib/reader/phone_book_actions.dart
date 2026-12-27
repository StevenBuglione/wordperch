import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import 'again.dart';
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
    final again = book.over ? session.readAgain : null;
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
                  : again != null
                  ? words.libraryListenAgain
                  : copy.percent == null
                  ? words.libraryListen
                  : words.libraryBookResume,
              playing != null ? Icons.pause_rounded : Icons.play_arrow_rounded,
              playing?.pause ?? (again == null ? listen : () => again(book)),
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
        if (again != null) {
          return _ReadAgain(mode, (way) => again(book, way: way));
        }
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

class _ReadAgain extends StatelessWidget {
  const _ReadAgain(this.mode, this.again);
  final ReadingWay mode;
  final ValueChanged<ReadingWay> again;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final aloud = mode == ReadingWay.listen;
    return Wrap(
      alignment: WrapAlignment.center,
      runSpacing: 10,
      spacing: 11,
      children: [
        action(
          aloud ? words.libraryListenAgain : words.libraryReadAgain,
          readingAction(words, mode, false).$2,
          () => again(mode),
          primary: true,
          prominent: true,
          size: 50,
        ),
        if (!aloud)
          circle(
            words.libraryListenAgain,
            Icons.headphones_outlined,
            () => again(ReadingWay.listen),
            size: 50,
          ),
      ],
    );
  }
}
