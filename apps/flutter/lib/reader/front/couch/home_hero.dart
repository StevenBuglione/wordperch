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
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_spot.dart';
import '../../returning/home_card.dart';
import '../../shelves.dart';
import '../home_opening.dart';
import '../parts.dart';
import '../reading_button.dart';
import '../seated_cover.dart';
import 'look.dart';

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

  static const cover = 540.0;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(CouchSize.edge, 0, CouchSize.edge, 44),
    child: Row(
      spacing: 76,
      children: [
        ExcludeSemantics(
          child: SeatedCover(session, CoverRef.of(book), cover, widest: 460),
        ),
        Expanded(
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: cover),
            child: ValueListenableBuilder(
              valueListenable: session.readingSpot,
              builder: (context, spot, _) =>
                  _words(context, spot?.book.id == book.id ? spot : null),
            ),
          ),
        ),
      ],
    ),
  );

  Widget _words(BuildContext context, ReadingSpot? saved) {
    final words = context.words;
    final standing = HomeOpening.standing(
      context,
      book,
      saved,
      named: (chapter, title) => namedChapter(words, chapter, title),
    );
    final share = saved == null ? book.share : saved.share;
    final long = book.title.length > 44;
    final back = returning;
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: text(
            book.title,
            long ? 58 : CouchSize.hero,
            weight: FontWeight.w700,
            tracking: long ? -1.5 : -2,
            height: 1.07,
            lines: 3,
          ),
        ),
        if (book.author case final author?) ...[
          gap(12),
          text(author, 33, color: Tones.of(context).coverCaption, lines: 1),
        ],
        gap(26),
        text(
          standing.join('  ·  '),
          CouchSize.body,
          color: Tones.of(context).coverCaption,
          lines: 2,
        ),
        if (share != null && share > 0) ...[
          gap(18),
          SizedBox(width: 560, child: PlaceLine(share, height: 7)),
        ],
        gap(38),
        CouchWays(session, book, read, listen, details),
        if (back != null &&
            read != null &&
            !session.offline &&
            back.showsAt(DateTime.now()) &&
            !hasReadOn(back, book, saved)) ...[
          gap(26),
          _Return(back, () => read!(book)),
        ],
      ],
    );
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
        Builder(
          builder: (context) => Container(
            constraints: const BoxConstraints(maxWidth: 980),
            padding: const EdgeInsets.fromLTRB(28, 20, 28, 20),
            decoration: BoxDecoration(
              color: Standing.of(context)
                  ? null
                  : Tones.of(context).ink.withValues(alpha: .1),
              borderRadius: BorderRadius.circular(UiCorner.group),
            ),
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
        ),
        radius: UiCorner.group,
        grow: false,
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
