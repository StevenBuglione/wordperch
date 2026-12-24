import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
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

class RemoteKey extends StatelessWidget {
  const RemoteKey(
    this.target,
    this.node,
    this.label,
    this.press, {
    this.selected,
    this.icon,
    this.caption = false,
    this.collapsed = false,
    this.pausedIcon = false,
    super.key,
  });
  final PlayerTarget target;
  final FocusNode node;
  final String label;
  final VoidCallback press;
  final bool? selected;
  final bool caption, pausedIcon, collapsed;
  final PageIcon? icon;
  @override
  Widget build(BuildContext context) {
    final play = target == PlayerTarget.play;
    final dimension = play ? 92.0 : 76.0;
    return Semantics(
      selected: selected,
      value: collapsed ? label : null,
      child: Press(
        collapsed ? context.words.clientReadingMode : label,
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
                    : glyph != null && !caption || play
                    ? glass
                    : Colors.transparent,
                borderRadius: BorderRadius.circular(50),
              ),
              child: collapsed
                  ? Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        text(
                          label,
                          29,
                          bold: true,
                          color: ink,
                          lines: 1,
                          phone: PhoneText.title,
                        ),
                        gap(12),
                        WpGlyph(Icons.expand_more, size: 28, color: ink),
                      ],
                    )
                  : caption
                  ? Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        if (glyph != null) ...[
                          glyph.glyph(ink, size: 30),
                          gap(12),
                        ],
                        text(
                          label,
                          29,
                          bold: true,
                          color: ink,
                          lines: 1,
                          phone: PhoneText.title,
                        ),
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
                            phone: PhoneText.title,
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
