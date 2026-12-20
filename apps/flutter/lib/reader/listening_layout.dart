import 'package:flutter/material.dart';

import '../kit.dart';
import '../ui/adaptive.dart';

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
      decoration: d.landscapeTablet && !d.compactTablet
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
    super.key,
  });

  final Widget body;
  final Widget? index;
  final double top, horizontal;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final split = d.landscapeTablet && !d.compactTablet;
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
              bottom: 0,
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
