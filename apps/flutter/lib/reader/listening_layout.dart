import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../domain/cover_shape.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import 'corners/room.dart';
import 'page_room.dart';

class ListeningMetrics {
  ListeningMetrics({
    required Size viewport,
    required double screenHeight,
    required bool mobile,
    required double typeScale,
    double wrapped = 0,
    EdgeInsets? corners,
  }) {
    final h = viewport.height, width = viewport.width;
    final sideways = h < 480 && width > 530;
    landscape = sideways || corners != null && h < _low && width >= _beside;
    phone = mobile && !landscape;
    short = h <= 630;
    final lettering = _letters + wrapped;
    _corners =
        landscape &&
            corners != null &&
            (!sideways ||
                _reaches(corners, h, _keys + 18 + lettering * typeScale))
        ? corners
        : null;
    foot = !phone
        ? _corners?.bottom ?? 0
        : corners != null && h < _shallow
        ? math.max(_foot, corners.bottom)
        : _foot;
    final free = h - (_corners?.vertical ?? topBand + foot + 8);
    letters = switch ((corners, _corners)) {
      (null, _) => double.infinity,
      (_, null) when landscape => double.infinity,
      (_, null) => math.max(1, (free - _keys - _least - 12) / lettering),
      _ => math.max(1, (free - _keys - 6) / lettering),
    };
    largeType = math.min(typeScale, letters) > 1.28;
    final maxCover =
        screenHeight *
        (landscape
            ? .68
            : phone
            ? .48
            : short
            ? .38
            : .50);
    gapY = _corners != null
        ? 6.0
        : landscape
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
              headingAndClock * math.min(typeScale, letters) +
              gapY * (1 + .46 + 1) +
              (largeType ? 24 : 12)
        : math.max(
            (short ? 201.0 : 238.0) + gapY * 2 + (largeType ? 48 : 0),
            phone ? _keys + gapY + _letters * math.min(typeScale, letters) : 0,
          );
    final wraps = largeType && !landscape
        ? wrapped * math.min(typeScale, letters)
        : 0.0;
    height = math.max(
      48.0,
      [
        maxCover,
        width * (phone && !short ? 1.06 : .99),
        (_corners == null ? h - (phone ? topBand + foot + 8 : 44) : free) -
            reserve -
            wraps,
        if (beside) cover(width) / CoverShape.unknown,
      ].reduce(math.min),
    );
    horizontal = landscape
        ? 14
        : width < 400
        ? 22
        : 30;
    broadest = (beside ? cover(width) : width - 2 * horizontal) / height;
  }

  late final bool landscape, phone, short, largeType;
  late final double gapY, height, horizontal, broadest, letters, foot;
  late final EdgeInsets? _corners;

  static const topBand = 58.0, column = 455.0;
  static const credited = (19 + 15 + 15) * 1.26;
  static const _low = 400.0, _beside = 360.0, _shallow = 520.0, _foot = 48.0;
  static const _keys = 44 + 60.0, _letters = (20 + 17 + 13) * 1.26;
  static const _least = 48.0, transport = 184.0;

  static bool _reaches(EdgeInsets corners, double h, double tall) {
    final middle = (20 + h) / 2;
    return tall / 2 >
        math.min(middle - corners.top, h - corners.bottom - middle);
  }

  bool get beside => _corners != null;

  double cover(double width) => math.min(width * .36, 260);

  double gap(double width) => width * .045;

  double controls(double width) =>
      math.max(math.min(348, width * .49), _corners == null ? 0 : transport);

  static EdgeInsets? cornersIn(BuildContext context) {
    if (!pageMeetsEdges(context)) return null;
    final outside = Navigator.of(context).context;
    final safe = MediaQuery.paddingOf(outside);
    final room = CornerRoom(MediaQuery.sizeOf(outside), safe);
    return EdgeInsets.only(
      top: room.close.bottom - safe.top,
      bottom:
          room.screen.height -
          safe.bottom -
          math.min(room.view.top, room.bottomMiddle - 22),
    );
  }

  Widget lettered(Widget controls) => letters.isFinite
      ? MediaQuery.withClampedTextScaling(
          maxScaleFactor: letters,
          child: controls,
        )
      : controls;

  double top(bool question) => landscape
      ? _corners?.top ?? 20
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
