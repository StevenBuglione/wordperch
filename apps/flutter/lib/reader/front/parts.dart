import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

Color quiet(BuildContext context) => Tones.of(context).secondary;

Color quietOnTint(BuildContext context) =>
    Tones.of(context).ink.withValues(alpha: .7);

Color readingGold(BuildContext context) =>
    Tones.of(context) == Tones.paper ? const Color(0xffb67a1e) : gold;

BorderSide hairline(BuildContext context) =>
    BorderSide(width: .5, color: Tones.of(context).ink.withValues(alpha: .16));

bool largeText(BuildContext context) =>
    MediaQuery.textScalerOf(context).scale(10) > 14;

bool giantText(BuildContext context) =>
    MediaQuery.textScalerOf(context).scale(17) > 36;

double pageRoom(BuildContext context, [double less = 0]) =>
    MediaQuery.sizeOf(context).width - UiEdge.page * 2 - less;

class FrontHeading extends StatelessWidget {
  const FrontHeading(this.title, {this.why, this.open, super.key});
  final String title;
  final String? why;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: Row(
            spacing: 4,
            children: [
              Flexible(
                child: text(
                  title,
                  PhoneText.heading.size,
                  weight: FontWeight.w700,
                  tracking: -.55,
                  height: 1.18,
                ),
              ),
              if (open != null)
                WpGlyph(Icons.chevron_right, size: 19, color: quiet(context)),
            ],
          ),
        ),
        if (why case final line?) ...[
          gap(2),
          text(
            line,
            PhoneText.second.size,
            color: quiet(context),
            tracking: -.2,
          ),
        ],
      ],
    );
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 14),
      child: switch (open) {
        final run? => Press(
          [title, ?why].join(', '),
          run,
          SizedBox(width: double.infinity, child: words),
          radius: UiCorner.small,
          grow: false,
        ),
        null => words,
      },
    );
  }
}

class FrontPanel extends StatelessWidget {
  const FrontPanel(
    this.name,
    this.open, {
    required this.child,
    this.fill,
    this.padding = const EdgeInsets.all(18),
    this.radius = UiCorner.group,
    super.key,
  });
  final String name;
  final VoidCallback open;
  final Widget child;
  final Color? fill;
  final EdgeInsets padding;
  final double radius;

  @override
  Widget build(BuildContext context) => Press(
    name,
    open,
    DecoratedBox(
      decoration: BoxDecoration(
        color: fill ?? tabFill(Tones.of(context)),
        borderRadius: BorderRadius.circular(radius),
      ),
      child: Padding(padding: padding, child: child),
    ),
    radius: radius,
    grow: false,
  );
}

class PlaceLine extends StatelessWidget {
  const PlaceLine(this.percent, {this.height = 3, super.key});
  final int percent;
  final double height;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: SizedBox(
      height: height,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(height),
        child: LinearProgressIndicator(
          value: percent / 100,
          minHeight: height,
          backgroundColor: Tones.of(context).ink.withValues(alpha: .16),
          color: readingGold(context),
        ),
      ),
    ),
  );
}

class FrontButton extends StatelessWidget {
  const FrontButton(
    this.label,
    this.run, {
    this.icon = Icons.menu_book,
    this.width,
    this.height = 50,
    this.hold,
    super.key,
  });
  final String label;
  final VoidCallback run;
  final VoidCallback? hold;
  final IconData? icon;
  final double? width;
  final double height;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final face = tones.isDark ? Colors.black : tones.canvas;
    final size = height < 44 ? PhoneText.second : PhoneText.body;
    return Press(
      label,
      run,
      Container(
        width: width,
        constraints: BoxConstraints(minHeight: height),
        padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 7),
        decoration: BoxDecoration(
          color: tones.ink,
          borderRadius: BorderRadius.circular(UiCorner.floating),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 8,
          children: [
            if (icon case final mark? when !giantText(context))
              WpGlyph(mark, size: 20, color: face),
            Flexible(
              child: text(
                label,
                size.size,
                align: TextAlign.center,
                weight: FontWeight.w600,
                color: face,
                tracking: -.3,
              ),
            ),
          ],
        ),
      ),
      radius: UiCorner.floating,
      grow: false,
      onLongPress: hold,
    );
  }
}

class TilePairs extends StatelessWidget {
  const TilePairs(this.tiles, {super.key});
  final List<Widget> tiles;

  @override
  Widget build(BuildContext context) {
    final across = largeText(context) ? 1 : 2;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: Column(
        spacing: 12,
        children: [
          for (var i = 0; i < tiles.length; i += across)
            IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 12,
                children: [
                  for (final tile in tiles.skip(i).take(across))
                    Expanded(child: tile),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class BesideOrBelow extends StatelessWidget {
  const BesideOrBelow(
    this.picture, {
    required this.child,
    this.gap = 12,
    this.alignment = CrossAxisAlignment.center,
    super.key,
  });
  final Widget picture, child;
  final double gap;
  final CrossAxisAlignment alignment;

  @override
  Widget build(BuildContext context) => giantText(context)
      ? Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: gap,
          children: [
            picture,
            SizedBox(width: double.infinity, child: child),
          ],
        )
      : Row(
          crossAxisAlignment: alignment,
          spacing: gap,
          children: [
            picture,
            Expanded(child: child),
          ],
        );
}

class FrontWaiting extends StatelessWidget {
  const FrontWaiting(this.heights, {super.key});
  final List<double> heights;

  @override
  Widget build(BuildContext context) => Semantics(
    label: context.words.commonLoading,
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: Column(
        spacing: 12,
        children: [
          for (final height in heights)
            Container(
              height: height,
              decoration: BoxDecoration(
                color: tabFill(Tones.of(context)),
                borderRadius: BorderRadius.circular(UiCorner.lifted),
              ),
            ),
        ],
      ),
    ),
  );
}

String grouped(BuildContext context, int count) {
  final mark = Localizations.localeOf(context).languageCode == 'es' ? '.' : ',';
  return '$count'.replaceAllMapped(RegExp(r'\B(?=(\d{3})+$)'), (_) => mark);
}

String bookCount(BuildContext context, int count) =>
    context.words.libraryBookCount(count, grouped(context, count));
