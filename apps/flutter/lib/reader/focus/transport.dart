import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import '../page_icons.dart';
import '../reading_session.dart';

class FocusTransport extends StatelessWidget {
  const FocusTransport(this.r, {required this.small, super.key});
  final ReadingSession r;
  final bool small;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final ink = Tones.of(context).ink;
    final size = small ? 46.0 : 54.0, play = small ? 54.0 : 68.0;
    Widget skip(int sign) => Press(
      sign < 0 ? w.readerChromeBackSentence : w.readerChromeAheadSentence,
      () => r.sentence(sign),
      SizedBox.square(
        dimension: size,
        child: Center(
          child: (sign < 0 ? PageIcon.backSentence : PageIcon.aheadSentence)
              .glyph(ink, size: size * .51),
        ),
      ),
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        skip(-1),
        gap(small ? 12 : 24),
        Press(
          w.readerChromePlay,
          r.toggle,
          SizedBox.square(
            dimension: play,
            child: Center(
              child: CustomPaint(
                painter: PlayGlyph(ink),
                size: Size.square(play * .65),
              ),
            ),
          ),
        ),
        gap(small ? 12 : 24),
        skip(1),
      ],
    );
  }
}

class PlayGlyph extends CustomPainter {
  const PlayGlyph([this.color = white]);
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    final d = size.shortestSide;
    canvas.scale(d, d);
    canvas.drawPath(
      Path()
        ..moveTo(.18, .16)
        ..quadraticBezierTo(.18, 0, .33, .08)
        ..lineTo(.91, .41)
        ..quadraticBezierTo(1.06, .50, .91, .59)
        ..lineTo(.33, .92)
        ..quadraticBezierTo(.18, 1, .18, .84)
        ..close(),
      Paint()..color = color,
    );
  }

  @override
  bool shouldRepaint(PlayGlyph oldDelegate) => color != oldDelegate.color;
}
