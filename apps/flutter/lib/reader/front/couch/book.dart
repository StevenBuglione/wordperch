import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/panel.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';
import '../../book_overview.dart';
import '../../chapter_name.dart';
import '../../components.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../plugins/views.dart';
import '../../reading_spot.dart';
import '../../shelves.dart';
import '../home_opening.dart';
import 'covers.dart';
import 'home_hero.dart';
import 'look.dart';
import 'opening.dart';

class CouchBook extends StatelessWidget {
  const CouchBook(
    this.session,
    this.book,
    this.view, {
    required this.read,
    required this.listen,
    required this.section,
    required this.more,
    required this.open,
    required this.retry,
    this.writer,
    this.series,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final Future<Details> view;
  final BookAction read, listen, open;
  final ValueChanged<String> section;
  final void Function(BuildContext button) more;
  final VoidCallback retry;
  final ValueChanged<String>? writer;
  final VoidCallback? Function(Details details)? series;

  @override
  Widget build(BuildContext context) => CouchPage(
    session,
    book,
    FutureBuilder<Details>(
      future: view,
      builder: (context, found) {
        final details = found.data;
        return CouchScroll([
          SliverToBoxAdapter(
            child: CouchOpening(
              session,
              details?.book ?? book,
              children: _words(context, details),
            ),
          ),
          if (found.hasError && details == null)
            SliverToBoxAdapter(child: CouchNote(humanError(found.error!)))
          else if (details != null)
            SliverToBoxAdapter(child: _below(context, details)),
        ]);
      },
    ),
  );

  List<Widget> _words(BuildContext context, Details? details) {
    final shown = details?.book ?? book;
    final author = shown.author ?? details?.writers.firstOrNull;
    final about = details?.about['summary'];
    return [
      CouchTitle(
        shown.title,
        over: details?.seriesLine(context.words, short: true),
      ),
      if (author != null) ...[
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
      gap(22),
      ValueListenableBuilder(
        valueListenable: session.readingSpot,
        builder: (context, spot, _) => _place(
          context,
          shown,
          details,
          spot?.book.id == shown.id ? spot : null,
        ),
      ),
      if (about is String && about.trim().isNotEmpty) ...[
        gap(20),
        _Synopsis(about.trim(), details!),
      ],
      gap(30),
      if (details != null && !details.canRead)
        CouchBand(
          child: CouchButton(
            context.words.libraryMore,
            Icons.more_horiz,
            () => more(context),
            first: true,
          ),
        )
      else
        CouchWays(session, shown, read, listen, null, more: more),
      gap(44),
    ];
  }

  Widget _place(
    BuildContext context,
    CatalogBook shown,
    Details? details,
    ReadingSpot? saved,
  ) {
    final share = saved == null ? shown.share : saved.share;
    final facts = details?.facts(context) ?? '';
    if (shown.percent <= 0 && saved == null && facts.isNotEmpty) {
      return CouchStanding(facts, null);
    }
    return CouchStanding(
      HomeOpening.standing(
        context,
        shown,
        saved,
        named: (chapter, title) => namedChapter(context.words, chapter, title),
      ).join('  ·  '),
      share,
    );
  }

  Widget _below(BuildContext context, Details details) {
    final words = context.words;
    final series = booksIn(details.series, 'books');
    final all = series.isEmpty ? null : this.series?.call(details);
    final author = details.book.author ?? details.writers.firstOrNull;
    const between = SizedBox(height: CouchSize.between);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (details.chapters.isNotEmpty && details.canRead) ...[
          ChapterLane(details, section),
          between,
        ],
        if (series.length > 1) ...[
          BookLane(
            session,
            details.series['name'] as String? ?? words.librarySeries,
            series,
            open,
            start: series.indexWhere((one) => one.id == book.id) + 1,
            memory: 'book-series',
            all: all == null ? null : (name: words.libraryHomeSeeAll, run: all),
          ),
          between,
        ],
        if (writer case final visit? when author != null) ...[
          CouchBand(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: CouchButton(
                  words.libraryBookBy(author),
                  Icons.person_outline,
                  () => visit(author),
                ),
              ),
            ),
          ),
          between,
        ],
        if (!session.offline)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
            child: CouchBand(
              child: PluginSurface(
                PluginViews(session.api, PluginSlot.details, book: book.id),
              ),
            ),
          ),
      ],
    );
  }
}

class _Synopsis extends StatelessWidget {
  const _Synopsis(this.words, this.details);
  final String words;
  final Details details;

  static const _room = EdgeInsets.symmetric(horizontal: 24, vertical: 16);

  @override
  Widget build(BuildContext context) => Transform.translate(
    offset: Offset(-_room.left, 0),
    child: CouchBand(
      child: Press(
        '${context.words.readerAboutBook}, $words',
        () => unawaited(
          showCouchPanel<void>(
            context,
            dismiss: context.words.commonClose,
            builder: (_) => _About(words, details),
          ),
        ),
        Builder(
          builder: (context) {
            final up = Standing.of(context);
            return AnimatedContainer(
              duration: motion(context, CouchLook.change.inMilliseconds),
              padding: _room,
              decoration: BoxDecoration(
                color: Tones.of(context).ink.withValues(alpha: up ? .17 : 0),
                borderRadius: BorderRadius.circular(UiCorner.group),
                border: Border.all(
                  width: 2,
                  color: Tones.of(context).ink.withValues(alpha: up ? .55 : 0),
                ),
              ),
              child: text(
                words.replaceAll(RegExp(r'\s+'), ' '),
                27,
                height: 1.38,
                tracking: -.2,
                lines: 3,
                color: up
                    ? Tones.of(context).ink
                    : Tones.of(context).coverCaption,
              ),
            );
          },
        ),
        look: FocusLook.own,
      ),
    ),
  );
}

class _About extends StatelessWidget {
  const _About(this.words, this.details);
  final String words;
  final Details details;

  @override
  Widget build(BuildContext context) => CouchPages(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          details.book.title,
          46,
          weight: FontWeight.w700,
          tracking: -1.2,
          height: 1.1,
        ),
        if (details.facts(context) case final facts when facts.isNotEmpty) ...[
          gap(12),
          text(facts, 26, color: Tones.of(context).coverCaption),
        ],
        gap(30),
        text(words, CouchSize.body, height: 1.48),
      ],
    ),
  );
}

class ChapterLane extends StatelessWidget {
  const ChapterLane(this.details, this.open, {super.key});
  final Details details;
  final ValueChanged<String> open;

  static const _size = Size(396, 206);

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final chapters = details.chapters;
    final book = details.book;
    final at = chapters.indexWhere((one) => one['chapter'] == book.chapter);
    String name(Json one) =>
        namedChapter(words, one['chapter'] as int?, one['title'] as String?) ??
        words.libraryBookChapters;
    return CouchBand(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          CouchHeading(words.libraryBookChapters),
          CouchShelf(
            memory: 'chapters',
            count: chapters.length,
            start: at < 0 ? 0 : at,
            width: _size.width,
            height:
                _size.height +
                CouchSize.lines(context, CouchSize.name, 2) -
                CouchSize.name * 1.26 * 2,
            space: 28,
            name: (i) => name(chapters[i]),
            open: (i) => open(chapters[i]['href'] as String),
            cell: (context, i) => _Chapter(
              chapters[i],
              read: book.percent >= 100 || at > i,
              here: at == i && book.percent > 0 && book.percent < 100,
            ),
          ),
        ],
      ),
    );
  }
}

class _Chapter extends StatelessWidget {
  const _Chapter(this.chapter, {required this.read, required this.here});
  final Json chapter;
  final bool read, here;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final number = chapter['chapter'] as int?;
    final title = namedChapter(words, null, chapter['title'] as String?);
    final minutes = StyleScope.pace(context).section(chapter);
    final caption = Tones.of(context).coverCaption;
    final plain = number == null ? null : words.libraryChapter(number);
    return CouchCard(
      radius: UiCorner.group,
      padding: const EdgeInsets.fromLTRB(28, 24, 28, 22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (plain != null && title != null)
            text(plain, CouchSize.note, color: caption, lines: 1),
          Expanded(
            child: text(
              title ?? plain ?? '',
              CouchSize.name,
              weight: FontWeight.w600,
              tracking: -.6,
              height: 1.18,
              lines: 2,
            ),
          ),
          Row(
            children: [
              if (here)
                Container(
                  width: 12,
                  height: 12,
                  margin: const EdgeInsets.only(right: 12),
                  decoration: const BoxDecoration(
                    color: gold,
                    shape: BoxShape.circle,
                  ),
                ),
              Expanded(
                child: text(
                  minutes == null ? '' : words.libraryMinutesShort(minutes),
                  CouchSize.note,
                  color: caption,
                  lines: 1,
                ),
              ),
              if (read) WpGlyph(Icons.check, size: 26, color: caption),
            ],
          ),
        ],
      ),
    );
  }
}
