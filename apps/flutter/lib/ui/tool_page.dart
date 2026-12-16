import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../app/navigation.dart';
import '../kit.dart';
import '../presets.dart';
import '../features/library/covers.dart';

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
    final wide = d.wide || d.short;
    final head = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        lead ?? Icon(icon, color: gold, size: d.couch ? 49 : 30),
        gap(14),
        text(
          title,
          d.couch
              ? 58
              : d.split
              ? 42
              : 34,
          book: true,
          height: 1.1,
        ),
        gap(10),
        if (description.isNotEmpty)
          text(description, d.meta, color: muted, height: 1.43),
      ],
    );
    final panel = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final w in controls) ...[w, gap(d.couch ? 14 : 9)],
      ],
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        Light(book, dim: .81),
        Padding(
          padding: EdgeInsets.fromLTRB(d.gutter, d.top, d.gutter, d.bottom),
          child: Column(
            children: [
              Row(
                children: [
                  circle(
                    'Back',
                    Icons.chevron_left,
                    nav.back,
                    size: d.couch ? 70 : 44,
                    flat: true,
                  ),
                  gap(6),
                  Expanded(
                    child: text(section, d.meta * 1.08, bold: true, lines: 1),
                  ),
                  ...actions,
                  circle(
                    'Home',
                    Icons.home_outlined,
                    () => nav.open(Scene.home),
                    size: d.couch ? 70 : 44,
                    flat: true,
                  ),
                ],
              ),
              Expanded(
                child: LayoutBuilder(
                  builder: (c, b) => SingleChildScrollView(
                    child: ConstrainedBox(
                      constraints: BoxConstraints(minHeight: b.maxHeight),
                      child: Center(
                        child: Container(
                          padding: EdgeInsets.symmetric(
                            vertical: d.couch ? 42 : 22,
                          ),
                          constraints: BoxConstraints(
                            maxWidth: wide
                                ? d.couch
                                      ? 1590
                                      : 1160
                                : 680,
                          ),
                          child: wide
                              ? Row(
                                  children: [
                                    Expanded(flex: 42, child: head),
                                    gap(d.couch ? 90 : 62),
                                    Expanded(flex: 58, child: panel),
                                  ],
                                )
                              : Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [head, gap(22), panel],
                                ),
                        ),
                      ),
                    ),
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
        padding: EdgeInsets.symmetric(
          vertical: d.couch ? 21 : 14,
          horizontal: d.couch ? 28 : 16,
        ),
        decoration: pane(
          radius: d.couch ? 24 : 16,
          fill: const Color(0x10ffffff),
        ),
        child: Row(
          children: [
            if (leading != null || icon != null) ...[
              leading ?? Icon(icon, size: d.meta * 1.33),
              gap(12),
            ],
            Expanded(
              flex: 3,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(title, d.meta, bold: true),
                  if (subtitle != null) ...[
                    gap(3),
                    text(subtitle!, d.meta * .9, color: muted),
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
            Icon(
              checked == true
                  ? Icons.check_circle_outline
                  : checked == false
                  ? Icons.circle_outlined
                  : value == null
                  ? Icons.chevron_right
                  : Icons.unfold_more,
              size: d.meta * 1.2,
              color: checked == true ? gold : muted,
            ),
          ],
        ),
      ),
      radius: 16,
      first: first,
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
