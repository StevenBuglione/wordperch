import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';

class ListeningMetrics {
  ListeningMetrics({
    required Size viewport,
    required double screenHeight,
    required bool mobile,
    required double typeScale,
  }) {
    final h = viewport.height, width = viewport.width;
    landscape = h < 480 && width > 530;
    phone = mobile && !landscape;
    _tall = h;
    short = h <= 630;
    largeType = typeScale > 1.28;
    final maxCover =
        screenHeight *
        (landscape
            ? .68
            : phone
            ? .48
            : short
            ? .38
            : .50);
    gapY = landscape
        ? 18.0
        : short
        ? 6.0
        : phone
        ? screenHeight * .025
        : screenHeight * .018;
    const slider = 44.0, transport = 64.0;
    const headingAndClock = (20 + 19) * 1.26 + 19;
    final reserve = landscape
        ? 0.0
        : phone && !short
        ? slider +
              transport +
              headingAndClock * typeScale +
              gapY * (1 + .46 + 1) +
              (largeType ? 24 : 12)
        : (short ? 201.0 : 238.0) + gapY * 2 + (largeType ? 48 : 0);
    height = math.max(
      48.0,
      math.min(
        math.min(maxCover, width * (phone && !short ? 1.06 : .99)),
        h - (phone ? topBand + foot + 8 : 44) - reserve,
      ),
    );
    horizontal = landscape
        ? 14
        : width < 400
        ? 22
        : 30;
  }

  late final bool landscape, phone, short, largeType;
  late final double gapY, height, horizontal, _tall;

  static const topBand = 58.0;
  static const _timeline = 44.0, _transport = 60.0;

  double headingTop({
    required double title,
    required double chapter,
    required double clock,
  }) {
    final controls =
        title + chapter + gapY * 1.46 + _timeline + clock + _transport;
    final above = height + gapY;
    final spare = _tall - topBand - foot - above - controls;
    return topBand + math.max(0, spare / 2) + above;
  }

  double get foot => phone ? 48 : 0;

  double top(bool question) => landscape
      ? 20
      : phone
      ? topBand
      : 38;
}

class ListeningBackdrop extends StatelessWidget {
  const ListeningBackdrop({
    required this.opened,
    required this.child,
    super.key,
  });

  final bool opened;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return AnimatedContainer(
      duration: motion(context, 340),
      curve: curve,
      decoration: d.splitPlayer
          ? BoxDecoration(
              gradient: LinearGradient(
                begin: AlignmentDirectional.centerStart,
                end: AlignmentDirectional.centerEnd,
                stops: const [.32, .58],
                colors: [
                  Colors.transparent,
                  Colors.black.withValues(alpha: opened ? .35 : 0),
                ],
              ),
            )
          : null,
      child: SafeArea(child: child),
    );
  }
}

class ListeningLayout extends StatelessWidget {
  const ListeningLayout({
    required this.body,
    required this.index,
    required this.top,
    required this.horizontal,
    this.foot = 0,
    super.key,
  });

  final Widget body;
  final Widget? index;
  final double top, horizontal, foot;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final split = d.splitPlayer;
    final opened = index != null;
    final duration = motion(context, 340);
    return LayoutBuilder(
      builder: (context, bounds) {
        final paneWidth = bounds.maxWidth * (split ? .52 : 1);
        return Stack(
          children: [
            AnimatedPositionedDirectional(
              duration: duration,
              curve: curve,
              start: 0,
              end: split && opened ? paneWidth : 0,
              bottom: foot,
              top: top,
              child: Visibility(
                visible: !opened || split,
                maintainSize: true,
                maintainState: true,
                maintainAnimation: true,
                child: LayoutBuilder(
                  builder: (context, box) => SingleChildScrollView(
                    physics: const ClampingScrollPhysics(),
                    padding: EdgeInsets.symmetric(horizontal: horizontal),
                    child: ConstrainedBox(
                      constraints: BoxConstraints(minHeight: box.maxHeight),
                      child: Center(child: body),
                    ),
                  ),
                ),
              ),
            ),
            PositionedDirectional(
              top: 54,
              bottom: 0,
              end: 0,
              width: paneWidth,
              child: IgnorePointer(
                ignoring: !opened,
                child: AnimatedSwitcher(
                  duration: duration,
                  switchInCurve: curve,
                  switchOutCurve: Curves.easeIn,
                  transitionBuilder: _indexTransition,
                  child: opened
                      ? ColoredBox(
                          color: split
                              ? Colors.transparent
                              : Tones.of(context).raised,
                          child: Padding(
                            padding: EdgeInsetsDirectional.only(
                              end: split ? 42 : 0,
                              top: 14,
                            ),
                            child: index,
                          ),
                        )
                      : null,
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

Widget _indexTransition(Widget child, Animation<double> progress) =>
    FadeTransition(
      opacity: progress,
      child: Builder(
        builder: (context) => SlideTransition(
          position: Tween<Offset>(
            begin: const Offset(.12, 0),
            end: Offset.zero,
          ).animate(progress),
          textDirection: Directionality.of(context),
          child: child,
        ),
      ),
    );
