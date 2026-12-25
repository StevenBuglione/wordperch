import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/focus_design.dart';
import '../../kit.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../library_session.dart';
import '../reading_session.dart';
import '../themes/dress.dart';
import '../themes/light.dart';
import 'palette.dart';

class MobileFocusCanvas extends StatelessWidget {
  const MobileFocusCanvas(
    this.session,
    this.book,
    this.r, {
    required this.playing,
    this.turning = false,
    this.sky,
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession? r;
  final bool playing, turning;
  final Widget? sky;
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
        final look = r?.look ?? StyleScope.of(context)?.settings;
        final page = look == null
            ? PageTone.night
            : PageTone.from(context, look);
        final paint = FocusPaint(
          look == null ? c.current : c.dressed(focusDress(look, page)),
          font: c.own ? profile.family : r?.pageFamily,
          brightness: c.brightness,
          contrast:
              MediaQuery.highContrastOf(context) ||
              Tones.of(context) == Tones.contrast,
        );
        final cover =
            !c.own ||
            paint.design.preset == FocusPreset.pure &&
                paint.design.ink(FocusInk.background) == null;
        return PhoneFocusStyle(
          profile,
          paint,
          covered: profile.covered,
          child: Stack(
            fit: StackFit.expand,
            children: [
              ExtraDim(
                c.brightness,
                child: ColoredBox(
                  color: paint.background,
                  child: IgnorePointer(
                    child:
                        sky != null && cover && !page.light && !paint.contrast
                        ? sky
                        : AnimatedOpacity(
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
                                ? ThemeLight(
                                    session,
                                    book,
                                    c.own ? PageTone.night : page,
                                    contrast: paint.contrast,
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
