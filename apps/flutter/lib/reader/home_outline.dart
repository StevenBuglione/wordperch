import 'package:material_ui/material_ui.dart';

import '../domain/home_shape.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/shimmer.dart';
import 'device_style.dart';
import 'front/home_opening.dart';
import 'front/parts.dart';
import 'i18n/language.dart';
import 'library_notice.dart';
import 'page_top.dart';
import 'wide/opening.dart';
import 'wide/parts.dart';
import 'wide/room.dart';

class HomeOutline extends StatelessWidget {
  const HomeOutline(this.shape, {super.key});
  final HomeShape shape;

  static bool fits(BuildContext context) => displayOf(context).mobile;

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
              child: SafeArea(
                top: false,
                bottom: false,
                child: OverflowBox(
                  alignment: Alignment.topCenter,
                  minHeight: 0,
                  maxHeight: double.infinity,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      SizedBox(height: status > 0 ? status : top),
                      displayOf(context).short
                          ? WideTitle(context.words.appTabHome)
                          : const PhoneHomeTitle(),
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
    final scaler = MediaQuery.textScalerOf(context);
    final tone = Tones.of(context);
    final fill = tone.ink.withValues(alpha: tone.isDark ? .16 : .11);
    final widest = pageRoom(context);
    Widget block(double width, double height, double radius) => Container(
      width: width < widest ? width : widest,
      height: height,
      decoration: BoxDecoration(
        color: fill,
        borderRadius: BorderRadius.circular(radius),
      ),
    );
    Widget line(PhoneText size, double width) => SizedBox(
      height: scaler.scale(size.size) * 1.21,
      child: Align(
        widthFactor: 1,
        child: block(
          scaler.scale(width),
          scaler.scale(size.size) * .72,
          UiCorner.small,
        ),
      ),
    );
    final cover = HomeOpening.coverHeight(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (shape.book && displayOf(context).short)
          Padding(
            padding: EdgeInsets.fromLTRB(
              WideRoom.sideOf(context),
              WideOpening.above(context),
              WideRoom.sideOf(context),
              46,
            ),
            child: Row(
              spacing: WideOpening.gapBeside(context),
              children: [
                block(
                  WideOpening.coverHeight(context) * 2 / 3,
                  WideOpening.coverHeight(context),
                  UiCorner.small,
                ),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    line(PhoneText.title, 196),
                    gap(8),
                    line(PhoneText.body, 230),
                    gap(16),
                    block(330, 3, 2),
                    gap(14),
                    block(330, 50, UiCorner.floating),
                  ],
                ),
              ],
            ),
          )
        else if (shape.book)
          Column(
            children: [
              gap(12),
              block(cover * 2 / 3, cover, UiCorner.small),
              gap(20),
              line(PhoneText.title, 196),
              gap(5),
              line(PhoneText.body, 190),
              gap(18),
              block(210, 3, 2),
              gap(14),
              block(210, 50, UiCorner.floating),
              gap(46),
            ],
          ),
        for (var i = 0; i < shape.shelves; i++)
          Padding(
            padding: EdgeInsets.fromLTRB(
              displayOf(context).short ? WideRoom.sideOf(context) : UiEdge.page,
              0,
              0,
              46,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                line(PhoneText.heading, i.isEven ? 184 : 162),
                gap(14),
                SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  physics: const NeverScrollableScrollPhysics(),
                  child: Row(
                    spacing: 18,
                    children: [
                      for (
                        var book = 0;
                        book < (displayOf(context).short ? 9 : 4);
                        book++
                      )
                        block(112, 168, UiCorner.small),
                    ],
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}
