import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../page_tone.dart';
import '../reading_session.dart';

class ReadingPanel extends StatelessWidget {
  const ReadingPanel(
    this.r, {
    required this.height,
    required this.child,
    super.key,
  });
  final ReadingSession r;
  final double height;
  final Widget child;

  static Color groundOf(ReadingSession r, BuildContext context, Tones tone) {
    final colors = PageTone.from(r.look).palette(context);
    if (tone == Tones.contrast) return tone.raised;
    return Color.alphaBlend(
      colors.ink.withValues(alpha: tone == Tones.paper ? .055 : .085),
      colors.background,
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r,
    child: child,
    builder: (context, child) {
      final colors = PageTone.from(r.look).palette(context);
      final tone = pageControlsTone(context, colors.background);
      return ToneScope(
        tone,
        child: Theme(
          data: readerTheme(tone, phone: true),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(8, 4, 8, 8),
            child: Container(
              height: height,
              clipBehavior: Clip.antiAlias,
              decoration: ShapeDecoration(
                color: groundOf(r, context, tone),
                shape: RoundedSuperellipseBorder(
                  borderRadius: BorderRadius.circular(UiCorner.floating),
                  side: BorderSide(
                    color: tone.ink.withValues(alpha: .1),
                    width: .6,
                  ),
                ),
                shadows: const [
                  BoxShadow(
                    color: Color(0x33000000),
                    blurRadius: 32,
                    offset: Offset(0, 6),
                  ),
                ],
              ),
              child: Material(type: MaterialType.transparency, child: child),
            ),
          ),
        ),
      );
    },
  );
}
