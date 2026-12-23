import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/haptics.dart';
import '../../../ui/wp_glyph.dart';
import '../../composer/copy.dart';
import '../motion.dart';
import '../session.dart';
import '../voice_mark.dart';

class LiveDock extends StatelessWidget {
  const LiveDock({
    required this.live,
    required this.motion,
    required this.status,
    required this.type,
    required this.end,
    required this.booked,
    super.key,
  });
  final LiveSession live;
  final LiveMotion motion;
  final String status;
  final VoidCallback type, end;
  final bool booked;
  static const height = 64.0;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final inverse = tone == Tones.paper
        ? Colors.white
        : const Color(0xff101012);
    Widget button(
      String label,
      IconData icon,
      VoidCallback run, {
      Color? fill,
      Color? color,
    }) => Press(
      label,
      run,
      Container(
        width: 48,
        height: 48,
        alignment: Alignment.center,
        decoration: BoxDecoration(shape: BoxShape.circle, color: fill),
        child: WpGlyph(icon, size: 24, color: color ?? tone.ink),
      ),
      grow: false,
    );
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.25,
      child: GlassSurface(
        radius: height / 2,
        child: SizedBox(
          height: height,
          child: Row(
            children: [
              SizedBox(width: booked ? 58 : 20),
              VoiceMark(motion, tone.ink),
              const SizedBox(width: 9),
              Expanded(
                child: Semantics(
                  liveRegion: true,
                  child: AnimatedSwitcher(
                    duration: MediaQuery.disableAnimationsOf(context)
                        ? Duration.zero
                        : const Duration(milliseconds: 260),
                    switchInCurve: const Interval(.45, 1),
                    switchOutCurve: const Interval(.55, 1),
                    layoutBuilder: (now, before) => Stack(
                      alignment: Alignment.centerLeft,
                      children: [...before, ?now],
                    ),
                    child: KeyedSubtree(
                      key: ValueKey(status),
                      child: text(
                        status,
                        16,
                        weight: FontWeight.w600,
                        tracking: -.3,
                        lines: 1,
                      ),
                    ),
                  ),
                ),
              ),
              button(
                live.muted ? ChatCopy.unmute : ChatCopy.mute,
                live.muted ? Icons.mic_off_outlined : Icons.mic_none_rounded,
                () {
                  Haptics.press();
                  live.mute(on: !live.muted);
                },
                fill: live.muted ? tone.ink : null,
                color: live.muted ? inverse : null,
              ),
              if (live.canType)
                button(ChatCopy.type, Icons.keyboard_outlined, type),
              const SizedBox(width: 2),
              button(
                ChatCopy.end,
                Icons.close_rounded,
                end,
                fill: const Color(0xffe5352b),
                color: Colors.white,
              ),
              const SizedBox(width: 8),
            ],
          ),
        ),
      ),
    );
  }
}
