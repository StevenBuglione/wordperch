import 'package:material_ui/material_ui.dart';

import '../../data/drawn_by.dart'
    if (dart.library.js_interop) '../../data/drawn_by_web.dart';
import '../../kit.dart';
import '../../ui/ground.dart';
import '../../ui/paper_glow.dart';
import '../../ui/silk_light.dart';
import '../composer/book_tint.dart';
import '../device_style.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../wide/beside.dart';

class NotesLight extends StatelessWidget {
  const NotesLight(this.session, this.book, {this.strength = 1, super.key});
  final LibrarySession session;
  final String? book;
  final double strength;

  @override
  Widget build(BuildContext context) {
    if (BesideList.of(context) != null) return const SizedBox.shrink();
    final edge = PhoneChrome.backgroundOf(context);
    final tone = Tones.of(context);
    final canvas = tone.navigationCanvas;
    final colored =
        tone != Tones.contrast &&
        !AccessScope.opaque(context) &&
        (StyleScope.of(context)?.settings.chrome.enabled('ambient') ?? true);
    return Positioned(
      top: -edge.top,
      bottom: -edge.bottom,
      left: -edge.left,
      right: -edge.right,
      child: IgnorePointer(
        child: ToneGround(
          canvas,
          child: !colored
              ? null
              : BookTint(
                  session,
                  book,
                  (context, colors) => tone == Tones.paper
                      ? AnimatedOpacity(
                          opacity: strength.clamp(.35, 1),
                          duration: motion(context, 500),
                          child: PaperGlow(colors),
                        )
                      : SilkLight(
                          colors,
                          canvas: canvas,
                          strength: strength,
                          still: drawnByProcessor,
                        ),
                ),
        ),
      ),
    );
  }
}
