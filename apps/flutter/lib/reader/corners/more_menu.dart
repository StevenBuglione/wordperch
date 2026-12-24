import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../i18n/language.dart';
import 'icons.dart';

typedef MenuRow = GlassMenuItem<VoidCallback>;

class ReadingMenu {
  const ReadingMenu({
    required this.contents,
    required this.find,
    required this.places,
    required this.themes,
    this.ask,
    this.talk,
    this.xray,
    this.own = const [],
    this.closed,
    this.music,
    this.notebook,
    this.about,
  });
  final VoidCallback contents, find, places, themes;
  final VoidCallback? ask, talk, xray, music, notebook, about;
  final List<MenuRow> own;
  final VoidCallback? closed;

  List<(String, IconData, VoidCallback)> first(ReaderStrings w) => [
    if (ask case final run?) (w.readerAsk, CornerIcons.ask, run),
    if (talk case final run?) (w.readerTalk, CornerIcons.talk, run),
    if (xray case final run?) (w.settingsXray, CornerIcons.xray, run),
  ];

  List<MenuRow?> rows(ReaderStrings w) {
    final last = [
      if (music case final run?)
        MenuRow(run, w.musicWhileReading, CornerIcons.music),
      if (notebook case final run?)
        MenuRow(run, w.readerNotebook, CornerIcons.notebook),
      if (about case final run?)
        MenuRow(run, w.readerAboutBook, CornerIcons.about),
    ];
    return [
      MenuRow(contents, w.readerContents, CornerIcons.contents),
      MenuRow(find, w.clientFindInBook, CornerIcons.find),
      MenuRow(places, w.readerBookmarksHighlights, CornerIcons.places),
      MenuRow(themes, w.readerThemesSettings, CornerIcons.themes),
      if (own.isNotEmpty) ...[null, ...own],
      if (last.isNotEmpty) ...[null, ...last],
    ];
  }

  Future<void> open(BuildContext anchor) async {
    final large = MediaQuery.textScalerOf(anchor).scale(17) > 22;
    final chosen = await showGlassPopover<VoidCallback>(
      anchor,
      dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
      origin: AlignmentDirectional.bottomEnd,
      width: large ? 340 : 272,
      builder: (_) => _Menu(this),
    );
    closed?.call();
    if (anchor.mounted) chosen?.call();
  }
}

class _Menu extends StatefulWidget {
  const _Menu(this.menu);
  final ReadingMenu menu;

  @override
  State<_Menu> createState() => _MenuState();
}

class _MenuState extends State<_Menu> {
  bool _inside = false;

  void _enter(VoidCallback? also) {
    also?.call();
    if (mounted) setState(() => _inside = true);
  }

  void _leave(VoidCallback? also) {
    also?.call();
    if (mounted) setState(() => _inside = false);
  }

  MenuRow? _watched(MenuRow? row) => row?.submenu == null
      ? row
      : MenuRow.submenu(
          row!.label,
          row.icon,
          row.submenu,
          body: row.body,
          onEnter: () => _enter(row.onEnter),
          onExit: () => _leave(row.onExit),
        );

  late final _rows = [
    for (final row in widget.menu.rows(context.words)) _watched(row),
  ];

  @override
  Widget build(BuildContext context) {
    final first = widget.menu.first(context.words);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!_inside && first.isNotEmpty) ...[
          Row(
            children: [
              for (final (label, icon, run) in first)
                Expanded(child: _large(context, label, icon, run)),
            ],
          ),
          Divider(
            indent: 8,
            endIndent: 8,
            height: 13,
            color: Tones.of(context).ink.withValues(alpha: .16),
          ),
        ],
        GlassMenuChoices(_rows, origin: AlignmentDirectional.bottomEnd),
      ],
    );
  }

  Widget _large(
    BuildContext context,
    String label,
    IconData icon,
    VoidCallback run,
  ) => Press(
    label,
    () => Navigator.pop(context, run),
    Padding(
      padding: const EdgeInsets.symmetric(vertical: 10, horizontal: 2),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          CornerMark(icon, size: 25, color: Tones.of(context).ink),
          gap(7),
          text(label, 13, lines: 1, align: TextAlign.center),
        ],
      ),
    ),
    radius: 18,
  );
}
