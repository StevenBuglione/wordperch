import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/library_notice.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import 'books.dart';
import 'home_sections.dart';
import 'jackets.dart';
import 'living_card.dart';
import 'pieces.dart';

class TileHome extends StatelessWidget {
  const TileHome({this.scroll, super.key});
  final ScrollController? scroll;

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: const PhoneHomeTitle(),
    (context, status) => ListView(
      controller: scroll,
      clipBehavior: Clip.none,
      padding: EdgeInsets.only(
        top: status + 8,
        bottom: PhoneChrome.clearanceOf(context) + 24,
      ),
      children: [
        const _OpenBook(),
        gap(12),
        const LivingCard(CatchUpMoment.away),
        gap(12),
        const _Pair(_Tonight(), _WeekAndSeries()),
        gap(12),
        const _Marked(),
        gap(12),
        const _Pair(_Open(room), _Open(dracula)),
        gap(12),
        const SeasonFeature(),
      ],
    ),
  );
}

class _Pair extends StatelessWidget {
  const _Pair(this.first, this.second);
  final Widget first, second;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 12,
        children: [
          Expanded(child: first),
          Expanded(child: second),
        ],
      ),
    ),
  );
}

class _OpenBook extends StatelessWidget {
  const _OpenBook();

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Panel(
      name: 'Resume The River Gate',
      child: Row(
        children: [
          const SeatedCover(riverGate, 198),
          gap(18),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  riverGate.title,
                  24,
                  weight: FontWeight.w700,
                  height: 1.1,
                  tracking: -.65,
                ),
                gap(6),
                text(
                  'Chapter 9\n18 minutes to go',
                  15,
                  color: quietOnTint(context),
                  height: 1.32,
                ),
                gap(16),
                const PlaceLine(41),
                gap(18),
                const ResumeButton(
                  'Resume',
                  height: 44,
                  width: double.infinity,
                ),
              ],
            ),
          ),
        ],
      ),
    ),
  );
}

class _Tonight extends StatelessWidget {
  const _Tonight();

  @override
  Widget build(BuildContext context) => Panel(
    name: 'The Call of the Wild, 2 hours 8 minutes',
    padding: const EdgeInsets.all(16),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          'Tonight',
          13,
          color: quietOnTint(context),
          weight: FontWeight.w500,
        ),
        text(
          spell(callWild.minutes),
          22,
          weight: FontWeight.w700,
          tracking: -.55,
        ),
        gap(14),
        const Center(child: SeatedCover(callWild, 172)),
      ],
    ),
  );
}

class _WeekAndSeries extends StatelessWidget {
  const _WeekAndSeries();

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 12,
    children: [
      Panel(
        name: 'Three hours 25 minutes this week',
        padding: const EdgeInsets.fromLTRB(16, 14, 16, 12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text('3 hr 25 min', 17, weight: FontWeight.w600, tracking: -.4),
            text('this week', 13, color: quietOnTint(context)),
            gap(8),
            const WeekBars(32),
          ],
        ),
      ),
      Expanded(
        child: Panel(
          name: 'Night Orchard, next in series',
          fill: JacketScope.tint(context, nightOrchard),
          padding: const EdgeInsets.all(14),
          child: Row(
            spacing: 11,
            children: [
              const SeatedCover(nightOrchard, 92),
              Expanded(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text('Next', 13, color: quietOnTint(context)),
                    text(
                      nightOrchard.title,
                      17,
                      weight: FontWeight.w600,
                      height: 1.15,
                      tracking: -.4,
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    ],
  );
}

class _Marked extends StatelessWidget {
  const _Marked();

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Panel(
      name: 'A line you marked',
      padding: const EdgeInsets.fromLTRB(20, 18, 20, 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            '“…little daily miracles, illuminations, matches struck '
            'unexpectedly in the dark.”',
            20,
            book: true,
            height: 1.25,
          ),
          gap(9),
          text(
            'To the Lighthouse, marked in March',
            13,
            color: quietOnTint(context),
          ),
        ],
      ),
    ),
  );
}

class _Open extends StatelessWidget {
  const _Open(this.book);
  final FrontBook book;

  @override
  Widget build(BuildContext context) => Panel(
    name: book.title,
    padding: const EdgeInsets.all(14),
    child: Row(
      spacing: 11,
      children: [
        SeatedCover(book, 92),
        Expanded(
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                book.title,
                15,
                weight: FontWeight.w600,
                lines: 3,
                height: 1.18,
                tracking: -.3,
              ),
              gap(3),
              text(
                '${spell(book.left!)} left',
                13,
                color: quietOnTint(context),
              ),
            ],
          ),
        ),
      ],
    ),
  );
}
