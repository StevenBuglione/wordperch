import 'package:flutter/material.dart';

import '../../domain/focus_design.dart';
import 'palette.dart';

class FocusGuide extends StatelessWidget {
  const FocusGuide(this.paint, {required this.top, super.key});
  final FocusPaint paint;
  final bool top;
  @override
  Widget build(BuildContext context) {
    final style = paint.design;
    final enabled = style.enabled(top ? FocusMark.top : FocusMark.bottom);
    final thickness = style.value(FocusDial.thickness).toDouble();
    final distance = style.value(FocusDial.gap).toDouble();
    final color = paint.guide;
    return SizedBox(
      height: distance + 12,
      child: enabled
          ? Align(
              alignment: top ? Alignment.topCenter : Alignment.bottomCenter,
              child: FractionallySizedBox(
                widthFactor: style.value(FocusDial.width) / 100,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  verticalDirection: top
                      ? VerticalDirection.down
                      : VerticalDirection.up,
                  children: [
                    Container(
                      height: thickness,
                      decoration: BoxDecoration(
                        color: color,
                        borderRadius: BorderRadius.circular(3),
                      ),
                    ),
                    Container(width: thickness + 1, height: 8, color: color),
                  ],
                ),
              ),
            )
          : null,
    );
  }
}
