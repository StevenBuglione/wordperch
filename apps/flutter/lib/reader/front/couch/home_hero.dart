import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/reading_settings.dart';
import '../../../domain/returning.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/glass_menu.dart';
import '../../chapter_name.dart';
import '../../desk/open.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_spot.dart';
import '../../returning/home_card.dart';
import '../../shelves.dart';
import '../home_opening.dart';
import '../reading_button.dart';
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
    builder: (context, spot, _) => CouchOpening(
      session,
      book,
      children: _words(context, spot?.book.id == book.id ? spot : null),
    ),
  );

  List<Widget> _words(BuildContext context, ReadingSpot? saved) {
    final words = context.words;
    final standing = HomeOpening.standing(
      context,
      book,
      saved,
      named: (chapter, title) => namedChapter(words, chapter, title),
    );
    final back = returning;
    return [
      CouchTitle(book.title),
      if (book.author case final author?) ...[
        gap(14),
        text(
          author,
          35,
          weight: FontWeight.w500,
          tracking: -.5,
          color: Tones.of(context).coverCaption,
          lines: 1,
        ),
      ],
      gap(28),
      CouchStanding(
        standing.join('  ·  '),
        saved == null ? book.share : saved.share,
      ),
      gap(42),
      CouchWays(session, book, read, listen, details),
      gap(44),
      if (back != null &&
          read != null &&
          !session.offline &&
          back.showsAt(DateTime.now()) &&
          !hasReadOn(back, book, saved))
        _Return(back, () => read!(book)),
    ];
  }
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

class CouchWays extends StatelessWidget {
  const CouchWays(
    this.session,
    this.book,
    this.read,
    this.listen,
    this.about, {
    this.more,
    this.label,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction? read, listen, about;
  final String? label;
  final void Function(BuildContext button)? more;

  Future<void> _choose(BuildContext context, ReadingWay now) async {
    final words = context.words;
    final names = {
      ReadingWay.focus: words.settingsFocus,
      ReadingWay.listen: words.settingsListen,
      ReadingWay.page: words.settingsPage,
    };
    final chosen = await showGlassMenu<ReadingWay>(
      context,
      dismiss: words.commonClose,
      origin: AlignmentDirectional.topStart,
      width: 360,
      items: [
        for (final MapEntry(:key, :value) in readingMarks.entries)
          GlassMenuItem(key, names[key]!, value, checked: key == now),
      ],
    );
    if (chosen == null) return;
    await readIn(session, book, chosen, () => read!(book));
  }

  @override
  Widget build(BuildContext context) => CouchBand(
    child: FutureBuilder<ReadingWay>(
      key: ValueKey(book.id),
      future: session.openingWay(book.id),
      builder: (context, state) {
        final way =
            session.returningWay(book.id) ?? state.data ?? ReadingWay.page;
        return Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 20,
          children: [
            if (read case final run?) ...[
              Builder(
                builder: (button) => CouchButton(
                  label ?? _named(context),
                  readingMarks[way],
                  () => run(book),
                  hold: () => unawaited(_choose(button, way)),
                  first: true,
                ),
              ),
              if (listen case final aloud?) _other(context, way, run, aloud),
            ],
            if (read case final run? when hasWhereStopped(session, book))
              CouchButton(
                context.words.couchWhereStopped,
                Icons.history,
                () => unawaited(
                  openWhereStopped(
                    context,
                    session,
                    book,
                    read: run,
                    listen: listen,
                  ),
                ),
                round: true,
              ),
            if (about case final tell?)
              CouchButton(
                context.words.readerAboutBook,
                Icons.info_outline,
                () => tell(book),
                round: true,
                first: read == null,
              ),
            if (more case final open?)
              Builder(
                builder: (button) => CouchButton(
                  context.words.libraryMore,
                  Icons.more_horiz,
                  () => open(button),
                  round: true,
                  first: read == null && about == null,
                ),
              ),
          ],
        );
      },
    ),
  );

  String _named(BuildContext context) => switch (book.status) {
    'finished' => context.words.notesOpenBook,
    'reading' => context.words.libraryBookResume,
    _ => context.words.libraryStartReading,
  };

  Widget _other(
    BuildContext context,
    ReadingWay way,
    BookAction read,
    BookAction aloud,
  ) => way == ReadingWay.listen
      ? CouchButton(
          context.words.settingsPage,
          Icons.menu_book,
          () => unawaited(
            readIn(session, book, ReadingWay.page, () => read(book)),
          ),
        )
      : CouchButton(
          context.words.settingsListen,
          Icons.headphones,
          () => aloud(book),
        );
}
