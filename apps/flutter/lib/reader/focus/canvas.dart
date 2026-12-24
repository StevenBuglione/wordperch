import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/focus_design.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../library_session.dart';
import 'palette.dart';

class MobileFocusCanvas extends StatelessWidget {
  const MobileFocusCanvas(
    this.session,
    this.book, {
    required this.playing,
    this.turning = false,
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final bool playing, turning;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final profile = session.focusProfile;
    return ListenableBuilder(
      listenable: profile,
      child: child,
      builder: (context, contents) {
        if (!profile.loaded) return const ColoredBox(color: Colors.black);
        final c = profile.collection;
        final paint = FocusPaint(
          c.current,
          font: profile.family,
          brightness: c.brightness,
          contrast:
              MediaQuery.highContrastOf(context) ||
              Tones.of(context) == Tones.contrast,
        );
        final cover =
            paint.design.preset == FocusPreset.pure &&
            paint.design.ink(FocusInk.background) == null;
        return PhoneFocusStyle(
          profile,
          paint,
          child: Stack(
            fit: StackFit.expand,
            children: [
              ExtraDim(
                c.brightness,
                child: ColoredBox(
                  color: paint.background,
                  child: IgnorePointer(
                    child: AnimatedOpacity(
                      opacity: playing ? 0 : 1,
                      curve: curve,
                      duration: motion(
                        context,
                        turning
                            ? 900
                            : playing
                            ? 140
                            : 220,
                      ),
                      child: cover
                          ? ToneScope(
                              paint.contrast ? Tones.contrast : Tones.phoneDark,
                              child: BookLight(
                                session,
                                book,
                                const SizedBox.expand(),
                                immersive: true,
                                dim: .44,
                                navigation: true,
                              ),
                            )
                          : const SizedBox.shrink(),
                    ),
                  ),
                ),
              ),
              contents!,
            ],
          ),
        );
      },
    );
  }
}
