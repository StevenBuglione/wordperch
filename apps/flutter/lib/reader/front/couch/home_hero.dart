import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../domain/returning.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/standing.dart';
import '../../chapter_name.dart';
import '../../desk/open.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_spot.dart';
import '../../returning/home_card.dart';
import '../../shelves.dart';
import '../home_opening.dart';
import 'doors.dart';
import 'look.dart';
import 'opening.dart';

class CouchHero extends StatelessWidget {
  const CouchHero(
    this.session,
    this.book, {
    required this.details,
    this.read,
    this.listen,
    this.returning,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction details;
  final BookAction? read, listen;
  final HomeReturn? returning;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: session.readingSpot,
    builder: (context, spot, _) =>
        _scene(context, spot?.book.id == book.id ? spot : null),
  );

  Widget _scene(BuildContext context, ReadingSpot? saved) {
    final words = context.words;
    final standing = HomeOpening.standing(
      context,
      book,
      saved,
      named: (chapter, title) => namedChapter(words, chapter, title),
    );
    final back = returning;
    final run = read, aloud = listen;
    return CouchOpening(
      session,
      book,
      name: '${book.title}, ${words.readerAboutBook}',
      details: details,
      words: [
        CouchTitle(book.title),
        gap(10),
        CouchPlace(
          standing.join('  ·  '),
          saved == null ? book.share : saved.share,
        ),
        if (back != null &&
            run != null &&
            !session.offline &&
            back.showsAt(DateTime.now()) &&
            !hasReadOn(back, book, saved)) ...[
          gap(26),
          _Return(back, () => run(book)),
        ],
      ],
      ways: run == null || aloud == null
          ? CouchButton(
              words.readerAboutBook,
              Icons.info_outline,
              () => details(book),
              first: true,
            )
          : CouchDoors(
              session,
              book,
              run,
              aloud,
              spot: saved,
              chapter: chapterWords(words, book, saved),
              stopped: hasWhereStopped(session, book)
                  ? () => unawaited(
                      openWhereStopped(
                        context,
                        session,
                        book,
                        read: run,
                        listen: aloud,
                      ),
                    )
                  : null,
            ),
    );
  }
}

String chapterWords(ReaderStrings words, CatalogBook book, ReadingSpot? saved) {
  final chapter = saved?.chapter ?? book.chapter;
  final title = saved == null ? book.chapterTitle : saved.chapterTitle;
  return namedChapter(words, null, title) ??
      (chapter == null || book.percent <= 0
          ? book.title
          : words.libraryChapter(chapter));
}

class _Return extends StatelessWidget {
  const _Return(this.returning, this.read);
  final HomeReturn returning;
  final VoidCallback read;

  @override
  Widget build(BuildContext context) {
    final (now, ago) = returnSaid(context, returning);
    return CouchBand(
      child: Press(
        [now, ?ago].join('. '),
        read,
        CouchCard(
          radius: UiCorner.group,
          padding: const EdgeInsets.fromLTRB(28, 20, 28, 20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(now, CouchSize.body, weight: FontWeight.w600, lines: 3),
              if (ago != null)
                text(
                  ago,
                  CouchSize.note,
                  color: Tones.of(context).coverCaption,
                ),
            ],
          ),
        ),
        look: FocusLook.own,
      ),
    );
  }
}
