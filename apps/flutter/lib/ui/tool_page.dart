import 'wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../app/navigation.dart';
import '../kit.dart';
import '../presets.dart';
import '../app/destination.dart';

/// Frozen JourneyLayout.Shell dimensions, including the landscape safe area.
extension _Journey on Display {
  double get space => couch
      ? 30
      : split
      ? 24
      : 16;
  double get meta => couch
      ? 26
      : split
      ? 17
      : 15;
  double get bodySize => couch
      ? 30
      : split
      ? 18
      : 17;
  double get headingSize => couch
      ? 68
      : split
      ? 41
      : short
      ? 29
      : 33;
  double get gutter =>
      side +
      (couch
          ? 20
          : wide
          ? (w < 1200 ? 38 : 64)
          : split
          ? 44
          : short
          ? 8
          : 20);
  double get pageWidth => couch
      ? 1520
      : wide
      ? 1170
      : 710;
}

class ToolPage extends StatelessWidget {
  const ToolPage(
    this.d,
    this.section,
    this.title,
    this.description, {
    super.key,
    required this.controls,
    this.lead,
    this.book = 0,
    this.icon = Icons.auto_stories_outlined,
    this.actions = const [],
  });
  final Display d;
  final String section, title, description;
  final int book;
  final List<Widget> controls, actions;
  final IconData icon;
  final Widget? lead;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final cover = const {
      Destination.copies,
      Destination.correct,
      Destination.send,
      Destination.loan,
    }.contains(nav.current.target);
    final split = !cover && (d.wide || d.short);
    final space = d.space;
    final head = Column(
      crossAxisAlignment: cover
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      spacing: space * .65,
      children: [
        if (lead != null)
          lead!
        else if (split && !d.short)
          WpGlyph(icon, color: gold, size: d.headingSize * .88),
        Semantics(
          header: true,
          child: text(title, d.headingSize, book: true, height: 1.11),
        ),
        if (description.isNotEmpty)
          text(description, d.bodySize, color: muted, height: 1.4),
      ],
    );
    final panel = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      spacing: space * .55,
      children: [
        if (!split) ...[head, gap(space)],
        ...controls,
      ],
    );
    Widget scroll(Widget content) => SingleChildScrollView(
      primary: false,
      padding: EdgeInsets.symmetric(vertical: space),
      child: SizedBox(width: double.infinity, child: content),
    );
    final button = d.couch ? 62.0 : 44.0;
    return Stack(
      fit: StackFit.expand,
      children: [
        Light(book, dim: .64),
        Padding(
          padding: EdgeInsets.fromLTRB(d.gutter, d.top, d.gutter, d.bottom),
          child: Column(
            children: [
              Padding(
                padding: EdgeInsets.symmetric(vertical: d.short ? 4 : 10),
                child: Row(
                  spacing: d.w <= 402 || d.short ? 9 : 18,
                  children: [
                    circle('Back', Icons.chevron_left, nav.back, size: button),
                    Expanded(
                      child: text(
                        section,
                        d.meta + 2,
                        bold: true,
                        lines: 1,
                        height: 1.16,
                      ),
                    ),
                    ...actions,
                    circle(
                      'Home',
                      Icons.home_outlined,
                      () => nav.open(Scene.home),
                      size: button,
                    ),
                  ],
                ),
              ),
              Expanded(
                child: Center(
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: cover ? 740 : d.pageWidth,
                    ),
                    child: split
                        ? Row(
                            spacing: space * 2.35,
                            children: [
                              Expanded(flex: 83, child: scroll(head)),
                              Expanded(flex: 117, child: scroll(panel)),
                            ],
                          )
                        : scroll(panel),
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class ToolRow extends StatelessWidget {
  const ToolRow(
    this.d,
    this.title,
    this.onTap, {
    super.key,
    this.subtitle,
    this.value,
    this.icon,
    this.leading,
    this.checked,
    this.first = false,
  });
  final Display d;
  final String title;
  final String? subtitle, value;
  final IconData? icon;
  final Widget? leading;
  final bool? checked;
  final bool first;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Semantics(
    toggled: checked,
    child: Press(
      title,
      onTap,
      Container(
        constraints: BoxConstraints(minHeight: d.couch ? 80 : 52),
        padding: EdgeInsets.symmetric(
          vertical: d.space * .57,
          horizontal: d.space,
        ),
        decoration: pane(
          radius: 20,
          fill: checked == true
              ? const Color(0x18ffffff)
              : const Color(0x0cffffff),
        ),
        child: Row(
          children: [
            if (leading != null || icon != null) ...[
              leading ??
                  WpGlyph(
                    icon,
                    size: d.meta + 6,
                    color: checked == true ? gold : white,
                  ),
              gap(d.space * .57),
            ],
            Expanded(
              flex: 3,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(title, d.bodySize),
                  if (subtitle != null) ...[
                    gap(3),
                    text(subtitle!, d.meta, color: muted, height: 1.32),
                  ],
                ],
              ),
            ),
            if (value != null) ...[
              gap(8),
              Flexible(
                flex: 2,
                child: text(
                  value!,
                  d.meta,
                  color: muted,
                  align: TextAlign.right,
                ),
              ),
              gap(6),
            ],
            WpGlyph(
              checked == true
                  ? Icons.check_circle_outline
                  : checked == false
                  ? Icons.circle_outlined
                  : value == null
                  ? Icons.chevron_right
                  : Icons.unfold_more,
              size: d.meta + (checked == null ? 1 : 6),
              color: checked == true ? gold : muted,
            ),
          ],
        ),
      ),
      grow: false,
      radius: 20,
      first: d.couch && first,
    ),
  );
}

class OptionDial extends StatelessWidget {
  const OptionDial(
    this.d,
    this.label,
    this.choices,
    this.index,
    this.change, {
    super.key,
  });
  final Display d;
  final String label;
  final List<String> choices;
  final int index;
  final ValueChanged<int> change;
  @override
  Widget build(BuildContext context) => ToolRow(
    d,
    label,
    () => change((index + 1) % choices.length),
    value: choices[index],
  );
}
