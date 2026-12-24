import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/glass_menu.dart';
import '../i18n/language.dart';
import 'icons.dart';

typedef MenuRow = GlassMenuItem<VoidCallback>;

class ReadingMenu {
  const ReadingMenu({
    required this.contents,
    required this.find,
    required this.themes,
    this.ask,
    this.talk,
    this.xray,
    this.own = const [],
    this.closed,
    this.notebook,
    this.music,
  });
  final VoidCallback contents, find, themes;
  final VoidCallback? ask, talk, xray, notebook, music;
  final List<MenuRow> own;
  final VoidCallback? closed;

  List<MenuRow> top(ReaderStrings w) => [
    if (ask case final run?) MenuRow(run, w.readerAsk, CornerIcons.ask),
    if (talk case final run?) MenuRow(run, w.readerTalk, CornerIcons.talk),
    if (xray case final run?) MenuRow(run, w.settingsXray, CornerIcons.xray),
  ];

  List<MenuRow?> rows(ReaderStrings w) => [
    MenuRow(contents, w.readerContents, CornerIcons.contents),
    MenuRow(find, w.clientFindInBook, CornerIcons.find),
    MenuRow(themes, w.readerThemesSettings, CornerIcons.themes),
    ...own,
    if (notebook case final run?)
      MenuRow(run, w.readerNotebook, CornerIcons.notebook),
    if (music case final run?) MenuRow(run, w.musicTitle, CornerIcons.music),
  ];

  Future<void> open(BuildContext anchor) async {
    final words = anchor.words;
    final chosen = await showGlassMenu<VoidCallback>(
      anchor,
      dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
      origin: AlignmentDirectional.bottomEnd,
      top: top(words),
      items: rows(words),
    );
    closed?.call();
    if (anchor.mounted) chosen?.call();
  }
}
