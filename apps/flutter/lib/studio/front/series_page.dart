import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/faded_glass.dart';
import '../../ui/riding_title.dart';
import '../../ui/wp_glyph.dart';
import 'about_sheet.dart';
import 'books.dart';
import 'fact_strip.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'jackets.dart';
import 'pieces.dart';
import 'reading_order.dart';
import 'resume_ways.dart';

class FrontSeriesPage extends StatelessWidget {
  const FrontSeriesPage(
    this.series, {
    this.scroll,
    this.flies = false,
    super.key,
  });
  final FrontSeries series;
  final ScrollController? scroll;
  final bool flies;

  @override
  Widget build(BuildContext context) {
    final route = flies ? ModalRoute.of(context)?.animation : null;
    final page = ReachTop(
      heading: route == null
          ? GroupTop(series.name)
          : FadedGlass.over(
              route.drive(CurveTween(curve: const Interval(.45, .9))),
              GroupTop(series.name),
            ),
      (context, status) => GroupWash(
        _lead,
        child: ListView(
          controller: scroll,
          clipBehavior: Clip.none,
          padding: EdgeInsets.only(
            top: status - 36,
            bottom: PhoneChrome.clearanceOf(context) + 24,
          ),
          children: [
            CoverFan(series, 178, flies: flies),
            gap(18),
            _Facts(series),
            if (series.description case (final heading, final words)) ...[
              gap(22),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: pageEdge),
                child: AboutText(
                  words,
                  heading: heading,
                  name: heading ?? 'About ${series.name}',
                  open: () => showBlurb(
                    context,
                    heading ?? 'About ${series.name}',
                    words,
                  ),
                ),
              ),
            ],
            if (SeriesFacts.of(series) case final facts
                when facts.length > 1) ...[
              gap(22),
              FactStrip(facts),
            ],
            gap(26),
            ReadingOrder(series),
          ],
        ),
      ),
    );
    return route == null ? page : _Unveiled(route, _lead, child: page);
  }

  FrontBook get _lead => series.next?.book ?? series.books.first;
}

class _Unveiled extends StatelessWidget {
  const _Unveiled(this.route, this.book, {required this.child});
  final Animation<double> route;
  final FrontBook book;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: route,
    child: child,
    builder: (context, page) {
      final t = route.value;
      return Stack(
        fit: StackFit.expand,
        children: [
          Visibility.maintain(visible: t >= .4, child: page!),
          if (t < 1)
            IgnorePointer(
              child: Opacity(
                opacity: t < .4 ? t / .4 : 1 - (t - .4) / .6,
                child: ReachTop(
                  (context, _) =>
                      GroupWash(book, child: const SizedBox.expand()),
                  fades: false,
                ),
              ),
            ),
        ],
      );
    },
  );
}

class CoverFan extends StatelessWidget {
  const CoverFan(
    this.series,
    this.height, {
    this.flies = false,
    this.arriving = kAlwaysCompleteAnimation,
    super.key,
  });
  final FrontSeries series;
  final double height;
  final bool flies;
  final Animation<double> arriving;

  @override
  Widget build(BuildContext context) {
    final shown = series.front.take(5).toList();
    final lean = shown.length == 2 ? height * .2 : 0.0;
    return SizedBox(
      height: height,
      child: Stack(
        alignment: Alignment.bottomCenter,
        clipBehavior: Clip.none,
        children: [
          for (final (i, book) in shown.indexed.toList().reversed)
            Transform.translate(
              offset: Offset(_across(i) * height - lean, 0),
              child: FlyingCover(
                book,
                height *
                    (i == 0
                        ? 1
                        : i < 3
                        ? .84
                        : .68),
                tag: flies && i < 3 ? (series.name, i) : null,
              ),
            ),
        ],
      ),
    );
  }

  static double _across(int i) => switch (i) {
    0 => 0,
    1 => .44,
    2 => -.44,
    3 => .74,
    _ => -.74,
  };
}

class _Facts extends StatelessWidget {
  const _Facts(this.series);
  final FrontSeries series;

  @override
  Widget build(BuildContext context) {
    final next = series.next;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 32),
      child: Column(
        children: [
          LargeTitle(
            Semantics(
              header: true,
              child: text(
                series.name,
                28,
                weight: FontWeight.w700,
                tracking: -.85,
                height: 1.09,
                align: TextAlign.center,
              ),
            ),
          ),
          Press(
            series.author,
            () {},
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 10),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 4,
                children: [
                  Flexible(child: text(series.author, 20, book: true)),
                  WpGlyph(
                    Icons.chevron_right,
                    size: 15,
                    color: quietOnTint(context),
                  ),
                ],
              ),
            ),
          ),
          gap(8),
          if (next == null)
            text('You’ve finished every one.', 17, tracking: -.3)
          else ...[
            HoldToChoose(
              label: next.book!.state == Shelved.reading
                  ? 'Resume ${next.label}'
                  : series.begun
                  ? 'Continue with ${next.label}'
                  : 'Start ${next.label}',
              width: largeText(context) ? null : 250,
            ),
            if (series.skipped case final gone?) ...[
              gap(10),
              text(
                'Book $gone isn’t on your shelf.',
                15,
                color: quietOnTint(context),
                tracking: -.2,
                align: TextAlign.center,
              ),
            ],
          ],
        ],
      ),
    );
  }
}
