import 'package:material_ui/material_ui.dart';

import '../domain/home_shape.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/cover_layout.dart';
import '../ui/shimmer.dart';
import 'cover_stage.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'library_notice.dart';
import 'page_top.dart';

class HomeOutline extends StatelessWidget {
  const HomeOutline(this.shape, {super.key});
  final HomeShape shape;

  static bool fits(BuildContext context) {
    final d = displayOf(context);
    return d.mobile && !d.short;
  }

  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context);
    final top = MediaQuery.paddingOf(context).top;
    return ReachTop(
      (context, status) => Semantics(
        label: context.words.commonLoading,
        child: ExcludeSemantics(
          child: IgnorePointer(
            child: ClipRect(
              child: OverflowBox(
                alignment: Alignment.topCenter,
                minHeight: 0,
                maxHeight: double.infinity,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    SizedBox(height: status > 0 ? status : top),
                    const PhoneHomeTitle(),
                    _Settling(
                      key: style == null
                          ? null
                          : GlobalObjectKey((HomeOutline, style)),
                      child: shape.empty
                          ? const Padding(
                              padding: EdgeInsets.only(top: 220),
                              child: Center(
                                child: CircularProgressIndicator.adaptive(),
                              ),
                            )
                          : Shimmer(_Blocks(shape)),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class OpeningMark extends StatelessWidget {
  const OpeningMark({super.key});

  @override
  Widget build(BuildContext context) => Center(
    child: _Settling(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text('WordPerch', 28, bold: true, book: true),
          gap(18),
          const CircularProgressIndicator.adaptive(),
        ],
      ),
    ),
  );
}

class _Settling extends StatelessWidget {
  const _Settling({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: const Duration(milliseconds: 520),
    curve: MediaQuery.disableAnimationsOf(context)
        ? const Threshold(.4)
        : const Interval(.4, 1, curve: Curves.easeOut),
    child: child,
    builder: (_, shown, child) => Opacity(opacity: shown, child: child),
  );
}

class _Blocks extends StatelessWidget {
  const _Blocks(this.shape);
  final HomeShape shape;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final scaler = MediaQuery.textScalerOf(context);
    final tone = Tones.of(context);
    final fill = tone.ink.withValues(alpha: tone.isDark ? .16 : .11);
    final edge = d.discoveryEdge;
    final widest = d.w - edge * 2;
    Widget block(double width, double height, double radius) => Container(
      width: width < widest ? width : widest,
      height: height,
      decoration: BoxDecoration(
        color: fill,
        borderRadius: BorderRadius.circular(radius),
      ),
    );
    Widget line(double size, double width) => SizedBox(
      height: scaler.scale(size) * 1.21,
      child: Align(
        widthFactor: 1,
        child: block(scaler.scale(width), scaler.scale(size) * .72, 6),
      ),
    );
    Widget heading(double width) => Padding(
      padding: EdgeInsets.symmetric(horizontal: edge),
      child: Align(alignment: Alignment.centerLeft, child: line(25, width)),
    );
    Widget row(double gap, List<Widget> children) => SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      physics: const NeverScrollableScrollPhysics(),
      padding: EdgeInsets.symmetric(horizontal: edge),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: gap,
        children: children,
      ),
    );
    final cover = d.coverHeight(context);
    final jacket = d.shelfHeight;
    final caption = scaler.scale(17) * 2.85 + 12;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (shape.book)
          CoverStage(
            art: block(cover * .7, cover, 8),
            introduction: Column(
              children: [line(28, 196), gap(2), line(20, 112)],
            ),
            progress: Padding(
              padding: EdgeInsets.only(top: d.homeGap * .42),
              child: line(16, 150),
            ),
            actions: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 11,
              children: [block(158, 50, 25), block(50, 50, 25)],
            ),
          ),
        if (shape.book && shape.catchUp) ...[
          gap(4),
          heading(216),
          gap(14),
          row(10, [
            for (final width in [110.0, 146.0, 150.0]) block(width, 48, 24),
          ]),
          gap(34),
        ],
        for (var i = 0; i < shape.shelves; i++) ...[
          heading(i.isEven ? 204 : 182),
          gap(12),
          row(14, [
            for (var book = 0; book < 3; book++)
              Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  block(jacket * .675, jacket, 8),
                  gap(8),
                  line(17, 104),
                  line(16, 78),
                ],
              ),
          ]),
          gap(caption - 8 - scaler.scale(33) * 1.21 + 31),
        ],
      ],
    );
  }
}
