import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'books.dart';
import 'jackets.dart';
import 'pieces.dart';

class NextInSeries extends StatelessWidget {
  const NextInSeries({super.key});

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Panel(
      name: 'Night Orchard, next in The Orchard Books',
      fill: JacketScope.tint(context, nightOrchard),
      padding: const EdgeInsets.fromLTRB(20, 20, 18, 20),
      child: Flex(
        direction: largeText(context) ? Axis.vertical : Axis.horizontal,
        crossAxisAlignment: largeText(context)
            ? CrossAxisAlignment.start
            : CrossAxisAlignment.end,
        mainAxisSize: MainAxisSize.min,
        spacing: 18,
        children: [
          SeatedCover(nightOrchard, largeText(context) ? 128 : 186),
          const Flexible(child: _SeriesWords()),
        ],
      ),
    ),
  );
}

class _SeriesWords extends StatelessWidget {
  const _SeriesWords();

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(
        'Next in your series',
        15,
        color: quietOnTint(context),
        height: 1.2,
        tracking: -.2,
      ),
      gap(6),
      text(
        nightOrchard.title,
        24,
        weight: FontWeight.w700,
        tracking: -.65,
        height: 1.1,
      ),
      gap(6),
      text('You finished Orchard on Sunday.', 15, height: 1.3, tracking: -.2),
      gap(12),
      text('Book 2 of 3  ·  6 hr 10 min', 13, color: quietOnTint(context)),
    ],
  );
}

class FinishTonight extends StatelessWidget {
  const FinishTonight({super.key});

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const Heading('Finish one tonight'),
      SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        clipBehavior: Clip.none,
        padding: const EdgeInsets.symmetric(horizontal: pageEdge),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 18,
          children: [
            for (final book in const [
              wallpaper,
              callWild,
              timeMachine,
              blueRoom,
            ])
              _TimedCover(book),
          ],
        ),
      ),
    ],
  );
}

class _TimedCover extends StatelessWidget {
  const _TimedCover(this.book);
  final FrontBook book;

  @override
  Widget build(BuildContext context) {
    final width = SeatedCover.measure(
      JacketScope.face(context, book),
      168,
      null,
    ).width;
    return SizedBox(
      width: width,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          CoverButton(book, 168),
          gap(11),
          text(
            spell(book.minutes),
            17,
            weight: FontWeight.w600,
            tracking: -.4,
            height: 1.15,
          ),
          text(book.title, 13, lines: 2, height: 1.2, color: quiet(context)),
        ],
      ),
    );
  }
}

class MarkedLine extends StatelessWidget {
  const MarkedLine({super.key});

  @override
  Widget build(BuildContext context) => Press(
    'A line you marked in To the Lighthouse',
    () {},
    Padding(
      padding: const EdgeInsets.symmetric(horizontal: 32),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            '“…little daily miracles, illuminations, matches struck '
            'unexpectedly in the dark.”',
            28,
            book: true,
            height: 1.2,
            tracking: -.45,
          ),
          gap(14),
          text('To the Lighthouse', 15, weight: FontWeight.w600, tracking: -.2),
          text('You marked this in March', 15, color: quiet(context)),
        ],
      ),
    ),
    radius: 18,
    grow: false,
  );
}

class AlsoReading extends StatelessWidget {
  const AlsoReading({super.key});

  @override
  Widget build(BuildContext context) => Column(
    children: [
      const Heading('Also open'),
      BookRowTile(room, trailing: '${spell(room.left!)} left'),
      BookRowTile(
        dracula,
        trailing: '${spell(dracula.left!)} left',
        last: true,
      ),
    ],
  );
}

class SeasonFeature extends StatelessWidget {
  const SeasonFeature({super.key});

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Panel(
      name: 'For the quiet days',
      fill: JacketScope.tint(context, northSouth),
      padding: const EdgeInsets.fromLTRB(20, 22, 20, 24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            'For the quiet days',
            28,
            book: true,
            weight: FontWeight.w500,
            tracking: -.5,
            height: 1.1,
          ),
          gap(5),
          text(
            'Three long ones between now and New Year',
            15,
            color: quietOnTint(context),
            tracking: -.2,
          ),
          gap(22),
          LayoutBuilder(
            builder: (context, box) => Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                for (final book in const [northSouth, middlemarch, moby])
                  CoverButton(book, (box.maxWidth - 28) / 2),
              ],
            ),
          ),
        ],
      ),
    ),
  );
}

class WeekOfReading extends StatelessWidget {
  const WeekOfReading({this.tall = 54, super.key});
  final double tall;

  static const days = [
    ('F', 22),
    ('S', 48),
    ('S', 74),
    ('M', 0),
    ('T', 18),
    ('W', 31),
    ('T', 12),
  ];

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text('3 hr 25 min', 22, weight: FontWeight.w700, tracking: -.55),
              text('read this week', 15, color: quiet(context)),
            ],
          ),
        ),
        WeekBars(tall),
      ],
    ),
  );
}

class WeekBars extends StatelessWidget {
  const WeekBars(this.tall, {super.key});
  final double tall;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 9,
      children: [
        for (final (i, (day, minutes)) in WeekOfReading.days.indexed)
          Column(
            spacing: 5,
            children: [
              Container(
                width: 11,
                height: minutes == 0 ? 3 : 6 + minutes / 74 * (tall - 6),
                decoration: BoxDecoration(
                  color: ink.withValues(alpha: i == 6 ? .95 : .34),
                  borderRadius: BorderRadius.circular(6),
                ),
              ),
              text(
                day,
                13,
                color: i == 6 ? white : quiet(context),
                height: 1.1,
              ),
            ],
          ),
      ],
    );
  }
}
