import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../domain/book_outline.dart';
import '../../../domain/book_parts.dart';
import '../../../kit.dart';
import '../../../ui/book_cloth.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';
import '../../chapter_name.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import 'chapter_place.dart';
import 'here_time.dart';
import 'look.dart';
import 'nearing.dart';
import 'poster.dart';

List<BookPart> partsOf(Details details) {
  final files = [for (final one in details.sections) one['href'] as String];
  final outline = outlineOf(details.contents, files);
  return switch (details.printed) {
    null => bookParts(outline, [
      for (final one in details.chapters) files.indexOf(one['href'] as String),
    ]),
    final printed => bookParts(printed.ordered(outline), [
      for (final at in printed.all.indexed) at.$1,
    ]),
  };
}

class ChapterCards extends StatefulWidget {
  const ChapterCards(
    this.session,
    this.details,
    this.open, {
    required this.parts,
    required this.near,
    this.place,
    super.key,
  });
  final LibrarySession session;
  final Details details;
  final ValueChanged<String> open;
  final List<BookPart> parts;
  final Nearing near;
  final ChapterPlace? place;

  @override
  State<ChapterCards> createState() => _ChapterCardsState();
}

class _ChapterCardsState extends State<ChapterCards> {
  late int _part = widget.parts.indexWhere(
    (part) => switch (widget.place?.at) {
      final at? => at >= part.first && at <= part.last,
      null => true,
    },
  );

  String _name(ReaderStrings words, Json one) =>
      namedChapter(words, one['chapter'] as int?, one['title'] as String?) ??
      sectionBeginning(words, one) ??
      words.libraryBookChapters;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final all = widget.details.chapters, parts = widget.parts;
    final from = parts.isEmpty ? 0 : parts[_part].first;
    final until = parts.isEmpty ? all.length : parts[_part].last + 1;
    final here = widget.place?.at;
    final start = here == null || here < from || here >= until
        ? 0
        : here - from;
    final heading = CouchHeading(words.libraryBookChapters);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (parts.isEmpty)
          heading
        else ...[
          NearFade(widget.near, leaves: true, child: heading),
          _Parts(
            [for (final part in parts) part.title],
            _part,
            (part) => setState(() => _part = part),
          ),
          gap(36),
        ],
        CouchShelf(
          key: ValueKey(_part),
          memory: 'chapters $_part',
          leads: true,
          count: until - from,
          start: start,
          width: ChapterCard.size.width,
          height: ChapterCard.tall(context),
          name: (i) => _name(words, all[from + i]),
          open: (i) => widget.open(all[from + i]['href'] as String),
          cell: (context, i) => ChapterCard(
            widget.session,
            widget.details,
            from + i,
            place: widget.place,
          ),
        ),
      ],
    );
  }
}

class _Parts extends StatelessWidget {
  const _Parts(this.names, this.at, this.choose);
  final List<String> names;
  final int at;
  final ValueChanged<int> choose;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
    child: Row(
      spacing: 18,
      children: [
        for (final (i, name) in names.indexed)
          Builder(
            builder: (context) => Focus(
              canRequestFocus: false,
              skipTraversal: true,
              onFocusChange: (on) {
                final box = context.findRenderObject();
                if (!on || box == null) return;
                unawaited(
                  Scrollable.of(context).position.ensureVisible(
                    box,
                    alignment: .5,
                    duration: motion(context, 240),
                    curve: Curves.easeOutCubic,
                  ),
                );
              },
              child: Semantics(
                selected: i == at,
                child: Press(
                  name,
                  () => choose(i),
                  _Part(name, i == at),
                  radius: 32,
                ),
              ),
            ),
          ),
      ],
    ),
  );
}

class _Part extends StatelessWidget {
  const _Part(this.name, this.chosen);
  final String name;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final up = Standing.of(context);
    return Container(
      constraints: const BoxConstraints(minHeight: 64),
      padding: const EdgeInsets.symmetric(horizontal: 30),
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: ink.withValues(alpha: chosen && !up ? .2 : 0),
        borderRadius: BorderRadius.circular(32),
      ),
      child: text(
        name,
        29,
        weight: FontWeight.w600,
        tracking: -.3,
        lines: 1,
        color: ink.withValues(alpha: chosen || up ? 1 : .62),
      ),
    );
  }
}

class ChapterCard extends StatelessWidget {
  const ChapterCard(
    this.session,
    this.details,
    this.at, {
    this.place,
    super.key,
  });
  final LibrarySession session;
  final Details details;
  final int at;
  final ChapterPlace? place;

  static const size = Size(410, 230);

  static double tall(BuildContext context) =>
      size.height +
      26 +
      31 +
      CouchSize.lines(context, 21, 1) +
      CouchSize.lines(context, 27, 1);

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final chapter = details.chapters[at];
    final here = place?.at;
    final current = here == at;
    final number = (chapter['chapter'] ?? chapter['part']) as int?;
    final title =
        namedChapter(words, null, chapter['title'] as String?) ??
        sectionBeginning(words, chapter);
    final read =
        details.book.finished ||
        chapter['completed'] == true ||
        here != null && at < here;
    final standing = current
        ? details.book.recorded
              ? words.couchChapterPlaying
              : words.couchChapterNow
        : here != null && at == here + 1
        ? words.couchChapterNext
        : read
        ? words.couchChapterRead
        : null;
    final pace = StyleScope.pace(context);
    final minutes = current
        ? place!.minutes(pace, details)
        : pace.section(chapter);
    final up = Standing.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        PosterFrame(
          width: size.width,
          height: size.height,
          child: _Face(
            session,
            CoverRef.of(details.book),
            number,
            number ?? at + 1,
            minutes == null ? null : shortTime(words, minutes),
            gone: current ? place?.gone : null,
          ),
        ),
        AnimatedContainer(
          duration: motion(context, CouchLook.change.inMilliseconds),
          curve: Curves.easeOutCubic,
          margin: EdgeInsets.only(top: up ? 26 : 16),
          padding: const EdgeInsets.fromLTRB(20, 14, 20, 14),
          decoration: BoxDecoration(
            color: Colors.white.withValues(alpha: up ? .14 : 0),
            borderRadius: BorderRadius.circular(18),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 3,
            children: [
              text(
                (standing ?? ' ').toUpperCase(),
                21,
                weight: FontWeight.w600,
                color: Colors.white.withValues(alpha: .62),
                lines: 1,
              ),
              text(
                title ??
                    (number == null
                        ? words.libraryBookChapters
                        : words.libraryChapter(number)),
                27,
                weight: FontWeight.w600,
                tracking: -.3,
                color: Colors.white,
                lines: 1,
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _Face extends StatelessWidget {
  const _Face(
    this.session,
    this.book,
    this.number,
    this.turned,
    this.time, {
    this.gone,
  });
  final LibrarySession session;
  final CoverRef book;
  final int? number;
  final int turned;
  final String? time;
  final double? gone;

  static const _wide = 2.2, _deep = 3.2;

  @override
  Widget build(BuildContext context) {
    final size = ChapterCard.size;
    final turn = (turned * 9 % 200) / 100;
    final down = turn > 1 ? 2 - turn : turn;
    return Stack(
      children: [
        Positioned.fill(
          child: ColoredBox(color: BookCloth.of(book.title).ground),
        ),
        Positioned(
          left: -size.width * (_wide - 1) / 2,
          top: -size.height * (_deep - 1) * down,
          width: size.width * _wide,
          height: size.height * _deep,
          child: SoftCover(session, book),
        ),
        const Positioned.fill(
          child: DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.bottomCenter,
                end: Alignment.topCenter,
                colors: [Color(0xad000000), Color(0x14000000)],
              ),
            ),
          ),
        ),
        if (number case final said?)
          Positioned(
            left: 26,
            top: 14,
            child: Text(
              '$said',
              textScaler: TextScaler.noScaling,
              style: const TextStyle(
                fontSize: 104,
                height: 1.2,
                fontWeight: FontWeight.w800,
                letterSpacing: -4,
                color: Color(0xf0ffffff),
              ),
            ),
          ),
        if (time case final left?)
          Positioned(
            left: 22,
            bottom: 18,
            child: gone == null
                ? Row(
                    spacing: 9,
                    children: [
                      const WpGlyph(
                        Icons.play_arrow_rounded,
                        size: 24,
                        color: Colors.white,
                      ),
                      text(left, 23, weight: FontWeight.w600, lines: 1),
                    ],
                  )
                : HereLine(
                    HereTime(left, gone!),
                    size: 23,
                    bar: const Size(50, 6),
                    gap: 9,
                  ),
          ),
      ],
    );
  }
}
