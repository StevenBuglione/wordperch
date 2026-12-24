import 'package:material_ui/material_ui.dart';

import '../../reader/perch/look.dart';
import '../../reader/perch/palette.dart';
import '../../ui/press.dart';
import '../../ui/typography.dart';
import 'ledge.dart';

class PlaceLine extends StatelessWidget {
  const PlaceLine(
    this.title,
    this.fact, {
    required this.clock,
    required this.open,
    this.art,
    this.strong = false,
    this.wrong = false,
    super.key,
  });
  final String title;
  final String? fact;
  final SceneClock clock;
  final VoidCallback open;
  final LedgeArt? art;
  final bool strong, wrong;

  static const tall = 66.0;

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final roomy = MediaQuery.textScalerOf(context).scale(17) <= 23;
    final standing = art;
    return Press(
      [title, ?fact].join(', '),
      open,
      Container(
        constraints: const BoxConstraints(minHeight: tall),
        decoration: BoxDecoration(
          border: Border(
            bottom: BorderSide(color: palette.ink.withValues(alpha: .2)),
          ),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(child: _words(context, palette)),
            if (roomy && standing != null)
              RepaintBoundary(
                child: CustomPaint(
                  size: Size(standing.width, tall - 1),
                  painter: LedgePainter(standing, clock),
                ),
              ),
            SizedBox(
              width: 40,
              height: tall - 1,
              child: Padding(
                padding: const EdgeInsets.only(left: 9),
                child: Icon(
                  Icons.arrow_forward_ios_rounded,
                  size: 15,
                  color: palette.ink.withValues(alpha: .33),
                ),
              ),
            ),
          ],
        ),
      ),
      radius: 0,
    );
  }

  Widget _words(BuildContext context, PerchPalette palette) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 11),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          title,
          style: type(
            17,
            weight: FontWeight.w600,
            tracking: -.25,
            color: palette.ink,
          ),
        ),
        if (fact case final line?)
          Padding(
            padding: const EdgeInsets.only(top: 1),
            child: Text(
              line,
              style: type(
                15,
                tracking: -.15,
                weight: strong || wrong ? FontWeight.w500 : FontWeight.w400,
                color: wrong
                    ? palette.wrong
                    : strong
                    ? palette.ink
                    : perchQuiet(context),
              ),
            ),
          ),
      ],
    ),
  );
}
