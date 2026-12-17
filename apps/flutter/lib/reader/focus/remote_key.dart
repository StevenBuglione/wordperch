import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import '../../kit.dart';
import '../page_icons.dart';
import 'transport.dart';

enum PlayerTarget {
  previous,
  play,
  ahead,
  speed,
  more,
  display,
  contents,
  ask,
  xray,
  track,
  focus,
  listen,
  page,
}

/// The TV player uses a solid focus fill. Text buttons keep their width
/// whether or not the remote is pointing at them.
class RemoteKey extends StatelessWidget {
  const RemoteKey(
    this.target,
    this.node,
    this.label,
    this.press, {
    this.selected,
    this.icon,
    this.caption = false,
    this.pausedIcon = false,
    super.key,
  });
  final PlayerTarget target;
  final FocusNode node;
  final String label;
  final VoidCallback press;
  final bool? selected;
  final bool caption, pausedIcon;
  final PageIcon? icon;
  @override
  Widget build(BuildContext context) {
    final play = target == PlayerTarget.play;
    final dimension = play ? 92.0 : 76.0;
    return Semantics(
      selected: selected,
      child: Press(
        label,
        press,
        ListenableBuilder(
          listenable: node,
          builder: (c, _) {
            final on = node.hasPrimaryFocus;
            final ink = on ? base : white;
            final glyph = icon;
            final fixed = play || glyph != null && !caption;
            return AnimatedContainer(
              duration: motion(c, 130),
              alignment: fixed || selected != null ? Alignment.center : null,
              height: selected != null ? 70 : dimension,
              width: fixed ? dimension : null,
              padding: fixed
                  ? null
                  : const EdgeInsets.symmetric(horizontal: 32),
              decoration: BoxDecoration(
                color: on
                    ? white
                    : selected == true
                    ? const Color(0x32ffffff)
                    : glyph != null || selected != null || play
                    ? glass
                    : Colors.transparent,
                borderRadius: BorderRadius.circular(50),
              ),
              child: caption
                  ? Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        if (glyph != null) ...[
                          glyph.glyph(ink, size: 30),
                          gap(12),
                        ],
                        text(label, 29, bold: true, color: ink, lines: 1),
                      ],
                    )
                  : play
                  ? pausedIcon
                        ? WpGlyph(Icons.pause_rounded, color: ink, size: 52)
                        : CustomPaint(
                            painter: PlayGlyph(ink),
                            size: const Size.square(44),
                          )
                  : glyph?.glyph(ink, size: 34) ??
                        Align(
                          widthFactor: 1,
                          child: text(
                            label,
                            29,
                            bold: true,
                            color: ink,
                            lines: 1,
                          ),
                        ),
            );
          },
        ),
        focusNode: node,
        solidFocus: true,
      ),
    );
  }
}
