import '../features/library/covers.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../app/destination.dart';
import '../app/navigation.dart';
import '../kit.dart';
import '../presets.dart';
import 'tool_page.dart';
import '../features/accounts/profile.dart';

/// Shared controls keep the settings rail, phone pages and task dialogs in sync.
class Controls {
  Controls(this.context, this.d, {this.select})
    : profile = context.watch<Profile>(),
      nav = context.read<AppNavigation>();
  final Profile profile;
  final BuildContext context;
  final Display d;
  final AppNavigation nav;
  final ValueChanged<Destination>? select;
  Widget link(
    Destination page, [
    String? subtitle,
    IconData? icon,
    String? label,
  ]) => ToolRow(
    d,
    label ?? page.label,
    () => (select ?? nav.go)(page),
    subtitle: subtitle,
    icon: icon,
  );
  Widget toggle(String label, [String? detail]) => ToolRow(
    d,
    label,
    () => profile.toggle(label),
    subtitle: detail,
    checked: profile.on(label),
  );
  Widget cycle(String id, String title, List<String> options) => OptionDial(
    d,
    title,
    options,
    profile.pick(id),
    (index) => profile.choose(id, index),
  );
  List<Widget> choose(String id, List<String> options) => [
    for (final (i, s) in options.indexed)
      ToolRow(
        d,
        s,
        () => profile.choose(id, i),
        checked: profile.pick(id) == i,
      ),
  ];
  Widget heading(String label) => Padding(
    padding: EdgeInsets.only(top: d.meta * .68),
    child: text(label, d.meta, color: muted, bold: true),
  );
  Widget note(String copy) => text(copy, d.meta, height: 1.46, color: muted);
  Widget quote(String label, String value) => Container(
    padding: EdgeInsets.all(d.meta),
    decoration: pane(radius: 18, fill: const Color(0x11ffffff)),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(label, d.meta * .92, color: gold),
        gap(6),
        text(value, d.meta * 1.16, book: true, height: 1.38),
      ],
    ),
  );
  Widget meter(double value) => LinearProgressIndicator(
    value: value,
    minHeight: d.couch ? 9 : 6,
    borderRadius: BorderRadius.circular(12),
    color: gold,
    backgroundColor: Colors.white12,
  );
  Widget field(String label, {int lines = 1}) => TextFormField(
    key: ValueKey(label),
    initialValue: profile.value(label),
    onChanged: (s) => profile.enter(label, s),
    maxLines: lines,
    style: type(d.meta),
    decoration: InputDecoration(
      filled: true,
      labelText: label,
      alignLabelWithHint: true,
      border: OutlineInputBorder(borderRadius: BorderRadius.circular(16)),
    ),
  );
  Widget button(
    String label,
    VoidCallback run, [
    IconData icon = Icons.check,
  ]) => action(label, icon, run, primary: true, tv: d.couch);
  Widget cancel() => action('Cancel', Icons.close, nav.back, tv: d.couch);
  Widget confirm(
    String label,
    String detail,
    String completed, [
    VoidCallback? after,
  ]) {
    final key = 'done:$label';
    if (profile.on(key)) {
      return ToolRow(
        d,
        completed,
        () => profile.toggle(key),
        subtitle: 'Undo',
        icon: Icons.undo,
      );
    }
    return ToolRow(
      d,
      label,
      () => sheet(
        context,
        label,
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            note(detail),
            gap(20),
            option(context, 'Confirm', Icons.check, () {
              profile.toggle(key);
              after?.call();
            }),
            option(context, 'Cancel', Icons.close, () {}),
          ],
        ),
      ),
    );
  }

  Widget covers(List<int> ids) => FittedBox(
    fit: BoxFit.scaleDown,
    alignment: Alignment.centerLeft,
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final i in ids)
          Padding(
            padding: const EdgeInsets.only(right: 6),
            child: Press(
              nav.data.catalog.books[i].title,
              () => nav.go(Destination.detail, id: i),
              Jacket(
                i,
                d.couch
                    ? 138
                    : d.mobile
                    ? 114
                    : 122,
              ),
            ),
          ),
      ],
    ),
  );
}
