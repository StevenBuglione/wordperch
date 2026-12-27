import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'circle_mark.dart';
import 'couch/standing.dart';
import 'navigation_mark.dart';
import 'press.dart';
import 'reader_sheet.dart';
import 'surfaces.dart';
import 'tokens.dart';
import 'tones.dart';
import 'typography.dart';
import 'wp_glyph.dart';

Widget action(
  String name,
  IconData? icon,
  VoidCallback run, {
  String? caption,
  bool primary = false,
  bool prominent = false,
  bool only = false,
  bool inRow = false,
  bool flat = false,
  bool first = false,
  bool tv = false,
  double? size,
  Color? tint,
  bool arrow = false,
  bool menu = false,
  FocusNode? focusNode,
  BoxDecoration? surface,
}) {
  final h = size ?? (tv ? UiSize.tvAction : UiSize.action);
  return Press(
    name,
    run,
    menu: menu,
    feel: primary || prominent,
    Builder(
      builder: (c) {
        final tones = Tones.of(c);
        final couch = televisionOf(c), lit = couch && Standing.of(c);
        final main = primary && !couch;
        final ink = tint ?? (main ? base : white);
        return Container(
          height: h,
          width: only ? h : null,
          padding: EdgeInsets.symmetric(
            horizontal: only
                ? 0
                : flat
                ? 7
                : tv
                ? 26
                : prominent
                ? 24
                : 16,
          ),
          decoration: flat || lit
              ? null
              : (AccessScope.opaque(c) ? null : surface) ??
                    pane(
                      fill: main ? tones.ink : tones.surface(c),
                      line: tones.ink.withValues(alpha: .095),
                    ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              if (prominent && icon != null)
                NavigationMark(icon, tones.resolve(ink), 22)
              else if (icon != null)
                only && !inRow
                    ? CircleMark(
                        icon,
                        h,
                        filled: !flat,
                        color: tones.resolve(ink),
                      )
                    : WpGlyph(
                        icon,
                        color: tones.resolve(ink),
                        size: tv ? 28 : 20,
                      ),
              if (!only) ...[
                if (icon != null) gap(8),
                Flexible(
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: text(
                      caption ?? name,
                      tv
                          ? 25
                          : prominent
                          ? 21
                          : 16,
                      tracking: prominent ? -.45 : 0,
                      color: ink,
                      weight: prominent ? FontWeight.w600 : FontWeight.w500,
                      phone: prominent ? PhoneText.lead : PhoneText.body,
                    ),
                  ),
                ),
                if (arrow)
                  WpGlyph(
                    Icons.keyboard_arrow_down_rounded,
                    color: tones.resolve(ink),
                    size: 18,
                  ),
              ],
            ],
          ),
        );
      },
    ),
    focusNode: focusNode,
    first: first,
  );
}

Widget circle(
  String name,
  IconData icon,
  VoidCallback run, {
  bool primary = false,
  bool flat = false,
  double size = UiSize.iconButton,
  bool first = false,
  Color? tint,
  BoxDecoration? surface,
  bool menu = false,
  bool inRow = false,
}) => action(
  name,
  icon,
  run,
  primary: primary,
  flat: flat,
  only: true,
  inRow: inRow,
  size: size,
  first: first,
  tint: tint,
  surface: surface,
  menu: menu,
);

Future<void> sheet(BuildContext context, String title, Widget child) {
  final tv = televisionOf(context);
  return showReaderSheet<void>(
    context: context,
    rounded: true,
    backgroundColor: Tones.of(context).raised,
    constraints: BoxConstraints(maxWidth: tv ? 860 : 570),
    builder: (c) => SafeArea(
      top: false,
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          onPhone(context, UiEdge.page, 22),
          0,
          onPhone(context, UiEdge.page, 22),
          36 + MediaQuery.viewInsetsOf(c).bottom,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            const SheetGrip(),
            gap(8),
            between([
              Flexible(child: text(title, tv ? 34 : 22, bold: true)),
              circle(
                MaterialLocalizations.of(c).closeButtonLabel,
                Icons.close,
                () => Navigator.pop(c),
              ),
            ]),
            gap(16),
            child,
          ],
        ),
      ),
    ),
  );
}

Widget option(
  BuildContext c,
  String name,
  IconData icon,
  VoidCallback run, {
  bool selected = false,
}) {
  final tv = televisionOf(c);
  return Press(
    name,
    () {
      Navigator.pop(c);
      run();
    },
    Container(
      height: tv ? 90 : 58,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      decoration: pane(radius: 14, fill: selected ? glass : Colors.transparent),
      child: Row(
        children: [
          WpGlyph(
            icon,
            size: tv ? 34 : 22,
            color: selected ? Tones.of(c).accent : Tones.of(c).secondary,
          ),
          gap(14),
          Expanded(child: text(name, tv ? 28 : 17, lines: 1)),
          if (selected) WpGlyph(Icons.check, color: Tones.of(c).accent),
        ],
      ),
    ),
    radius: 14,
  );
}

class DisclosureLabel extends StatelessWidget {
  const DisclosureLabel(
    this.name,
    this.size, {
    super.key,
    this.color = white,
    this.leading = false,
  });
  final String name;
  final double size;
  final Color color;
  final bool leading;
  @override
  Widget build(BuildContext context) {
    final icon = WpGlyph(
      Icons.expand_more_rounded,
      color: color,
      size: size * 1.14,
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (leading) ...[icon, gap(6)],
        Flexible(
          child: text(name, size, label: leading, color: color, lines: 1),
        ),
        if (!leading) ...[gap(5), icon],
      ],
    );
  }
}
