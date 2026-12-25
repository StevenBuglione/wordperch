import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'pages.dart';

class TvShown extends InheritedWidget {
  const TvShown(this.controls, {required super.child, super.key});
  final bool controls;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<TvShown>()?.controls ?? false;

  @override
  bool updateShouldNotify(TvShown old) => old.controls != controls;
}

class TvFoot extends StatelessWidget {
  const TvFoot({
    required this.share,
    required this.left,
    this.lead,
    this.right,
    this.ink = white,
    this.strength = 1,
    super.key,
  });
  final double share, strength;
  final String left;
  final String? lead, right;
  final Color ink;

  @override
  Widget build(BuildContext context) => Positioned(
    left: 96,
    right: 96,
    bottom: TvPages.rowBottom + 6,
    child: AnimatedOpacity(
      opacity: TvShown.of(context) ? 0 : strength,
      duration: motion(context, 320),
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.3,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          spacing: 18,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.baseline,
              textBaseline: TextBaseline.alphabetic,
              children: [
                Expanded(
                  child: Text.rich(
                    TextSpan(
                      children: [
                        if (lead case final lead?)
                          TextSpan(
                            text: '$lead   ',
                            style: type(
                              28,
                              weight: FontWeight.w600,
                            ).copyWith(color: ink),
                          ),
                        TextSpan(text: left),
                      ],
                    ),
                    style: type(26).copyWith(color: ink.withValues(alpha: .84)),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                gap(40),
                if (right case final right?)
                  text(right, 26, color: ink.withValues(alpha: .84), lines: 1),
              ],
            ),
            TvLineOfPlace(share, ink),
          ],
        ),
      ),
    ),
  );
}

class TvLineOfPlace extends StatelessWidget {
  const TvLineOfPlace(this.share, this.ink, {super.key});
  final double share;
  final Color ink;

  @override
  Widget build(BuildContext context) => ClipRRect(
    borderRadius: BorderRadius.circular(3),
    child: SizedBox(
      height: 6,
      width: double.infinity,
      child: ColoredBox(
        color: ink.withValues(alpha: .2),
        child: FractionallySizedBox(
          alignment: AlignmentDirectional.centerStart,
          widthFactor: share.clamp(0.0, 1.0),
          child: ColoredBox(color: Tones.of(context).notice),
        ),
      ),
    ),
  );
}
