import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import 'palette.dart';

class FocusGuide extends StatelessWidget {
  const FocusGuide(
    this.paint, {
    required this.top,
    required this.at,
    super.key,
  });
  final FocusPaint paint;
  final bool top;
  final double at;
  @override
  Widget build(BuildContext context) {
    final style = paint.design;
    final enabled = style.enabled(top ? FocusMark.top : FocusMark.bottom);
    final thickness = style.value(FocusDial.thickness).toDouble();
    final distance = style.value(FocusDial.gap).toDouble();
    final color = paint.guide;
    return SizedBox(
      height: distance + 12,
      child: !enabled
          ? null
          : LayoutBuilder(
              builder: (context, box) {
                final width = box.maxWidth * style.value(FocusDial.width) / 100;
                final pivot = box.maxWidth * at;
                final left = math.max(
                  0.0,
                  math.min(box.maxWidth - width, pivot - width / 2),
                );
                return Stack(
                  children: [
                    Positioned(
                      left: left,
                      width: width,
                      top: top ? 0 : null,
                      bottom: top ? null : 0,
                      height: thickness,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: color,
                          borderRadius: BorderRadius.circular(3),
                        ),
                      ),
                    ),
                    Positioned(
                      left: pivot - (thickness + 1) / 2,
                      width: thickness + 1,
                      height: 8,
                      top: top ? thickness : null,
                      bottom: top ? null : thickness,
                      child: ColoredBox(color: color),
                    ),
                  ],
                );
              },
            ),
    );
  }
}
