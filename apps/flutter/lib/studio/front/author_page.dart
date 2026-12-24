import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/riding_title.dart';
import 'books.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'jackets.dart';
import 'long_shelf.dart';
import 'pieces.dart';
import 'resume_ways.dart';

class FrontAuthorPage extends StatelessWidget {
  const FrontAuthorPage(this.author, {this.scroll, super.key});
  final FrontAuthor author;
  final ScrollController? scroll;

  List<Widget> _sections(BuildContext context) {
    final next = author.next;
    if (author.books.length == 1) return [_OnlyBook(author.books.single)];
    final rest = [
      for (final book in author.alone)
        if (book != next?.$2) book,
    ];
    return [
      if (next case (final why, final book)) _NextBook(why, book),
      if (author.series.isNotEmpty) ...[
        gap(38),
        const Heading('Series'),
        SeriesStacks(author.series),
      ],
      if (rest.isNotEmpty) ...[
        if (next != null || author.series.isNotEmpty) gap(38),
        LongShelf(
          author.series.isEmpty && next == null
              ? 'Books'
              : author.series.isEmpty
              ? 'The other ${rest.length}'
              : 'Not in a series',
          rest,
          notes: author.shared,
        ),
      ],
    ];
  }

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: GroupTop(author.name),
    (context, status) => GroupWash(
      author.next?.$2 ?? author.books.first,
      child: ListView(
        controller: scroll,
        clipBehavior: Clip.none,
        padding: EdgeInsets.only(
          top: status,
          bottom: PhoneChrome.clearanceOf(context) + 24,
        ),
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(pageEdge, 12, pageEdge, 24),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                LargeTitle(
                  MediaQuery.withClampedTextScaling(
                    maxScaleFactor: 1.35,
                    child: WriterName(
                      author.filed,
                      author.name.length > 22 ? 36 : 42,
                    ),
                  ),
                ),
                gap(8),
                text(_standing, 17, color: quietOnTint(context), tracking: -.3),
              ],
            ),
          ),
          ..._sections(context),
        ],
      ),
    ),
  );

  String get _standing {
    final count = author.books.length;
    if (count == 1) return 'One book on your shelf';
    return switch (author.read) {
      0 => '$count books, none finished yet',
      final read when read == count => 'You’ve finished all $count',
      final read => '$count books, $read finished',
    };
  }
}

class _NextBook extends StatelessWidget {
  const _NextBook(this.why, this.book);
  final String why;
  final FrontBook book;

  @override
  Widget build(BuildContext context) {
    final reading = book.state == Shelved.reading;
    final tall = largeText(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: pageEdge),
      child: Flex(
        direction: tall ? Axis.vertical : Axis.horizontal,
        crossAxisAlignment: tall
            ? CrossAxisAlignment.start
            : CrossAxisAlignment.end,
        mainAxisSize: MainAxisSize.min,
        spacing: tall ? 12 : 18,
        children: [
          CoverButton(book, tall ? 140 : 204),
          Flexible(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(why, 15, color: quietOnTint(context), tracking: -.2),
                gap(4),
                text(
                  book.title,
                  22,
                  weight: FontWeight.w700,
                  tracking: -.55,
                  height: 1.12,
                  lines: 4,
                ),
                gap(6),
                text(
                  reading
                      ? '${spell(book.left ?? book.minutes)} left'
                      : spell(book.minutes),
                  15,
                  color: quietOnTint(context),
                  tracking: -.2,
                ),
                if (reading) ...[gap(10), PlaceLine(book.percent)],
                gap(14),
                HoldToChoose(
                  label: reading ? 'Resume' : 'Start reading',
                  height: 44,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _OnlyBook extends StatelessWidget {
  const _OnlyBook(this.book);
  final FrontBook book;

  @override
  Widget build(BuildContext context) => Column(
    children: [
      gap(6),
      CoverButton(book, 336),
      gap(22),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 32),
        child: text(
          book.title,
          28,
          weight: FontWeight.w700,
          tracking: -.85,
          height: 1.09,
          align: TextAlign.center,
        ),
      ),
      gap(5),
      text(
        switch (book.state) {
          Shelved.finished => 'You finished this',
          Shelved.reading => '${spell(book.left ?? book.minutes)} left',
          Shelved.unread => spell(book.minutes),
        },
        17,
        color: quietOnTint(context),
        tracking: -.3,
      ),
      gap(18),
      HoldToChoose(
        label: switch (book.state) {
          Shelved.finished => 'Read again',
          Shelved.reading => 'Resume',
          Shelved.unread => 'Start reading',
        },
        width: 226,
      ),
    ],
  );
}

class SeriesStacks extends StatelessWidget {
  const SeriesStacks(this.all, {super.key});
  final List<FrontSeries> all;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 26,
      children: [
        for (final series in all)
          Press(
            series.name,
            () {},
            SizedBox(
              width: 150,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  CoverPile(series.front, 168, step: 14),
                  gap(12),
                  text(
                    series.name,
                    17,
                    weight: FontWeight.w600,
                    lines: 2,
                    height: 1.2,
                    tracking: -.35,
                  ),
                  gap(2),
                  text(
                    series.begun
                        ? '${series.read} of ${series.books.length} finished'
                        : plural(series.books.length, 'book'),
                    15,
                    color: quiet(context),
                    tracking: -.2,
                  ),
                  gap(8),
                  OrderLine(series, height: 4),
                ],
              ),
            ),
            radius: 8,
          ),
      ],
    ),
  );
}

class TitledGrid extends StatelessWidget {
  const TitledGrid(this.books, {this.notes = const {}, super.key});
  final List<FrontBook> books;
  final Map<FrontBook, String> notes;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: LayoutBuilder(
      builder: (context, box) {
        final across = largeText(context) ? 2 : 3;
        final cell = (box.maxWidth - 18 * (across - 1)) / across;
        return Column(
          spacing: 24,
          children: [
            for (var row = 0; row < books.length; row += across)
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 18,
                children: [
                  for (final book in books.skip(row).take(across))
                    SizedBox(width: cell, child: _cell(context, book, cell)),
                ],
              ),
          ],
        );
      },
    ),
  );

  String _note(FrontBook book) =>
      notes[book] ??
      (book.state == Shelved.finished ? 'Finished' : spell(book.minutes));

  Widget _cell(BuildContext context, FrontBook book, double cell) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      SizedBox(
        height: cell * 1.5,
        child: Align(
          alignment: AlignmentDirectional.bottomStart,
          child: CoverButton(book, cell * 1.5, widest: cell),
        ),
      ),
      gap(9),
      text(book.title, 15, lines: 3, tracking: -.2, height: 1.2),
      if (_note(book) case final note when note.isNotEmpty) ...[
        gap(2),
        text(note, 13, color: quiet(context)),
      ],
    ],
  );
}
