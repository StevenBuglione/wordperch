import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'seats.dart';

class UnmuteHint extends StatelessWidget {
  const UnmuteHint({
    required this.orb,
    required this.seats,
    required this.shown,
    required this.run,
    super.key,
  });
  final Rect orb;
  final LiveSeats seats;
  final bool shown;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final LiveSeats(:page, :safe, :sideways) = seats;
    final edge = math.max(safe.bottom, 14.0) + 12;
    final beside = orb.center.dx > page.width / 2 + 1;
    final tone = Tones.of(context);
    return Positioned(
      left: 16,
      right: beside
          ? page.width - orb.right
          : sideways
          ? seats.right + 16
          : 16,
      bottom: beside ? page.height - orb.top + 12 : edge,
      child: Align(
        alignment: beside || sideways
            ? Alignment.centerRight
            : Alignment.center,
        heightFactor: 1,
        child: AnimatedSwitcher(
          duration: motion(context, 200),
          transitionBuilder: FadedGlass.between,
          child: !shown
              ? const SizedBox.shrink()
              : GlassSurface(
                  overArtwork: true,
                  child: Press(
                    context.words.composerUnmute,
                    run,
                    Padding(
                      padding: const EdgeInsets.fromLTRB(16, 12, 20, 12),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          WpGlyph(
                            Icons.mic_off_outlined,
                            size: 20,
                            color: tone.ink,
                          ),
                          const SizedBox(width: 8),
                          Flexible(
                            child: text(
                              context.words.composerUnmute,
                              16,
                              weight: FontWeight.w600,
                              tracking: -.2,
                              phone: PhoneText.body,
                            ),
                          ),
                        ],
                      ),
                    ),
                    grow: false,
                  ),
                ),
        ),
      ),
    );
  }
}
