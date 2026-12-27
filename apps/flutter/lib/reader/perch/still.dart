import 'package:material_ui/material_ui.dart';

import '../../ui/fit_words.dart';
import '../../ui/motion.dart';
import '../../ui/typography.dart';
import 'look.dart';
import 'palette.dart';
import 'scene.dart';
import 'shapes.dart';
import 'stage.dart';

class PerchHeading extends StatelessWidget {
  const PerchHeading(
    this.title,
    this.about, {
    this.bird = true,
    this.typing = false,
    super.key,
  });
  final String title;
  final String? about;
  final bool bird, typing;

  @override
  Widget build(BuildContext context) {
    final roomy =
        MediaQuery.sizeOf(context).height >= 740 &&
        MediaQuery.textScalerOf(context).scale(17) <= 24;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TweenAnimationBuilder(
          tween: Tween<double>(end: typing || !roomy ? 0 : 1),
          duration: motion(context, 260),
          curve: Curves.easeOutCubic,
          builder: (context, shown, child) => shown == 0
              ? const SizedBox.shrink()
              : Opacity(
                  opacity: shown,
                  child: Align(
                    alignment: Alignment.bottomCenter,
                    heightFactor: shown,
                    child: child,
                  ),
                ),
          child: PerchStill(bird: bird),
        ),
        Semantics(
          header: true,
          child: FitWords(
            title,
            beside: 92,
            type(
              PhoneText.title.size,
              weight: FontWeight.w700,
              tracking: -.7,
              height: 1.16,
              color: perchPalette(context).ink,
            ),
            align: TextAlign.center,
          ),
        ),
        if (about case final line? when !typing || !roomy)
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 8, 8, 0),
            child: Text(
              line,
              textAlign: TextAlign.center,
              style: type(
                PhoneText.second.size,
                tracking: -.2,
                height: 1.4,
                color: perchQuiet(context),
              ),
            ),
          ),
      ],
    );
  }
}

class PerchStill extends StatefulWidget {
  const PerchStill({this.bird = true, super.key});
  final bool bird;

  static const _tall = 104.0, _short = 24.0, _scale = .44;

  @override
  State<PerchStill> createState() => _PerchStillState();
}

class _PerchStillState extends State<PerchStill> {
  Stage? stage;

  Stage _stage(PerchPalette palette) {
    if (stage case final ready? when ready.palette == palette) return ready;
    stage?.dispose();
    return stage = Stage(palette);
  }

  @override
  void dispose() {
    stage?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: RepaintBoundary(
      child: CustomPaint(
        size: Size.fromHeight(
          widget.bird ? PerchStill._tall : PerchStill._short,
        ),
        painter: _StillPainter(
          _stage(perchPalette(context)),
          bird: widget.bird,
        ),
      ),
    ),
  );
}

class _StillPainter extends CustomPainter {
  const _StillPainter(this.stage, {required this.bird});
  final Stage stage;
  final bool bird;

  @override
  void paint(Canvas canvas, Size size) {
    canvas
      ..save()
      ..translate(size.width / 2, size.height - 18)
      ..scale(PerchStill._scale)
      ..translate(-perchX, -perchY);
    stage.paintStill(canvas, bird: bird);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_StillPainter old) =>
      old.stage != stage || old.bird != bird;
}
