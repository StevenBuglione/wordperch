import 'package:material_ui/material_ui.dart';

import '../kit.dart';

Tones pageControlsTone(BuildContext context, Color paper) {
  if (ThemeData.estimateBrightnessForColor(paper) == Brightness.light) {
    return Tones.paper;
  }
  return Tones.of(context) == Tones.contrast ||
          MediaQuery.highContrastOf(context)
      ? Tones.contrast
      : Tones.phoneDark;
}

class PageUnderlay extends StatelessWidget {
  const PageUnderlay({required this.paper, required this.child, super.key});

  final Color paper;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final height = (MediaQuery.sizeOf(context).height * .18).clamp(90.0, 156.0);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned.fill(
          top: -height,
          child: IgnorePointer(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Container(
                  height: height,
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [paper.withValues(alpha: 0), paper],
                    ),
                  ),
                ),
                Expanded(child: ColoredBox(color: paper)),
              ],
            ),
          ),
        ),
        child,
      ],
    );
  }
}
