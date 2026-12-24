import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import 'books.dart';
import 'jackets.dart';
import 'pieces.dart';

class OrchardResults extends StatelessWidget {
  const OrchardResults({super.key});

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const _BestMatch(),
      gap(34),
      const Heading('Also matching'),
      const BookRowTile(orchard, note: 'Ada Wren', trailing: 'Finished'),
      const _SeriesRow(),
      gap(34),
      const Heading('In your highlights'),
      const _Found(),
    ],
  );
}

class _BestMatch extends StatelessWidget {
  const _BestMatch();

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Panel(
      name: 'Night Orchard, best match',
      fill: JacketScope.tint(context, nightOrchard),
      child: Row(
        children: [
          const SeatedCover(nightOrchard, 176),
          gap(18),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  nightOrchard.title,
                  24,
                  weight: FontWeight.w700,
                  tracking: -.65,
                  height: 1.1,
                ),
                gap(4),
                text(nightOrchard.author, 17, tracking: -.35),
                gap(4),
                text(
                  'Unread  ·  6 hr 10 min',
                  15,
                  color: quietOnTint(context),
                  tracking: -.2,
                ),
                gap(18),
                const ResumeButton('Read', height: 42),
              ],
            ),
          ),
        ],
      ),
    ),
  );
}

class _SeriesRow extends StatelessWidget {
  const _SeriesRow();

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: SizedBox(
      height: 86,
      child: Row(
        children: [
          const CoverPile([nightOrchard, orchard], 62, step: 6),
          gap(14),
          Expanded(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text('The Orchard Books', 17, tracking: -.35),
                gap(2),
                text('Series  ·  1 of 3 read', 15, color: quiet(context)),
              ],
            ),
          ),
          WpGlyph(Icons.chevron_right, size: 16, color: quiet(context)),
        ],
      ),
    ),
  );
}

class _Found extends StatelessWidget {
  const _Found();

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          '“Nobody owns an orchard. You look after it until somebody else '
          'does.”',
          20,
          book: true,
          height: 1.25,
        ),
        gap(7),
        text('Orchard, chapter 4', 15, color: quiet(context)),
      ],
    ),
  );
}

class PlainAnswer extends StatelessWidget {
  const PlainAnswer({super.key});

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: pageEdge),
        child: Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final part in const ['Unread', 'Under 3 hours'])
              _Understood(part),
          ],
        ),
      ),
      gap(24),
      const Heading('5 books', why: 'Shortest first'),
      for (final book in const [wallpaper, callWild, timeMachine, blueRoom])
        BookRowTile(book, trailing: spell(book.minutes)),
      BookRowTile(thinAir, trailing: spell(thinAir.minutes), last: true),
    ],
  );
}

class _Understood extends StatelessWidget {
  const _Understood(this.part);
  final String part;

  @override
  Widget build(BuildContext context) => Press(
    'Leave out $part',
    () {},
    Container(
      height: 36,
      padding: const EdgeInsetsDirectional.only(start: 14, end: 10),
      decoration: BoxDecoration(
        color: tabFill(Tones.of(context)),
        borderRadius: BorderRadius.circular(36),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 6,
        children: [
          text(part, 15, weight: FontWeight.w500, tracking: -.2),
          WpGlyph(Icons.close, size: 13, color: quiet(context)),
        ],
      ),
    ),
  );
}
