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
    final colors = PageTone.from(context, r.look).palette(context);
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
      final paper = PageTone.from(context, r.look).palette(context).background;
      final tone = pageControlsTone(context, paper);
      return ToneScope(
        tone,
        child: Theme(
          data: readerTheme(tone, phone: true),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(8, 4, 8, 8),
            child: SizedBox(
              height: height,
              child: GlassSurface(
                radius: UiCorner.floating,
                child: ClipRSuperellipse(
                  borderRadius: BorderRadius.circular(UiCorner.floating),
                  child: Material(
                    type: MaterialType.transparency,
                    child: child,
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    },
  );
}
