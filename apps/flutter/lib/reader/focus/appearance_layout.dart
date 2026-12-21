import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/reader_sheet.dart';
import 'appearance_editor.dart';
import 'palette.dart';

class FocusSheetLayout extends StatelessWidget {
  const FocusSheetLayout({
    required this.panel,
    required this.brightness,
    required this.paint,
    required this.fonts,
    required this.hasCopies,
    required this.progress,
    required this.preview,
    required this.menu,
    super.key,
  });
  final FocusPanel panel;
  final int fonts, brightness;
  final bool hasCopies, progress;
  final FocusPaint paint;
  final Widget preview, menu;

  @override
  Widget build(BuildContext context) {
    final landscape = displayOf(context).short;
    final safe = MediaQuery.paddingOf(context);
    final spacing = landscape ? 10.0 : 8.0;
    final radius = BorderRadius.circular(landscape ? 30 : 40);
    final large = MediaQuery.textScalerOf(context).scale(16) > 21;
    final route = ModalRoute.of(context)?.animation ?? kAlwaysCompleteAnimation;
    final travel = route.drive(CurveTween(curve: Easing.legacyDecelerate));
    final background = route.drive(CurveTween(curve: const Interval(0, .36)));
    final reveal = route.drive(
      CurveTween(curve: const Interval(.36, .85, curve: curve)),
    );
    return LayoutBuilder(
      builder: (context, box) {
        final height = box.maxHeight;
        final maxPanel = math.max(0.0, height - 176);
        final preferred = switch (panel) {
          FocusPanel.themes =>
            large
                ? height * .72
                : hasCopies
                ? 608.0
                : 478.0,
          FocusPanel.edit => height * .70,
          FocusPanel.color => height * .65,
          FocusPanel.font => 136.0 + 54 * fonts,
          FocusPanel.words => 308.0,
          FocusPanel.weight || FocusPanel.accentWeight => 410.0,
        };
        final h = math.min(
          large ? math.max(preferred, height * .61) : preferred,
          maxPanel,
        );
        final side = math.min(370.0, box.maxWidth * .52);
        final duration = motion(context, 275);
        return Stack(
          key: ValueKey(landscape),
          fit: StackFit.expand,
          children: [
            SlideTransition(
              position: travel.drive(
                Tween<Offset>(begin: const Offset(0, -1), end: Offset.zero),
              ),
              child: FadeTransition(
                opacity: background,
                child: ExtraDim(
                  brightness,
                  child: ColoredBox(
                    color: paint.background,
                    child: AnimatedPadding(
                      duration: duration,
                      curve: curve,
                      padding: EdgeInsets.only(
                        left: landscape ? safe.left : 0,
                        top: landscape ? 0 : 40,
                        right: landscape ? side + spacing + safe.right : 0,
                        bottom: landscape ? 0 : h + spacing,
                      ),
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          FadeTransition(opacity: reveal, child: preview),
                          if (progress)
                            Positioned(
                              bottom: 8,
                              left: 24,
                              right: 24,
                              child: LinearProgressIndicator(
                                value: .4,
                                minHeight: 3,
                                color: paint.progress,
                                backgroundColor: paint.progress.withValues(
                                  alpha: .2,
                                ),
                                borderRadius: BorderRadius.circular(6),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
            AnimatedPositioned(
              duration: duration,
              curve: curve,
              left: landscape ? null : spacing,
              right: spacing + (landscape ? safe.right : 0),
              bottom: spacing,
              width: landscape ? side : null,
              height: landscape ? height - 2 * spacing : h,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: const Color(0xb31c1c1f),
                  borderRadius: radius,
                ),
                child: ClipRRect(
                  borderRadius: radius,
                  child: SheetHeaderPull(
                    child: ExtraDim(brightness.clamp(60, 100), child: menu),
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}
