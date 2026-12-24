import 'package:material_ui/material_ui.dart';

import 'wp_symbol.dart';

enum MenuAnswer { ready, awaited, working }

class GlassMenuItem<T> {
  const GlassMenuItem(
    this.value,
    this.label,
    this.icon, {
    this.checked,
    this.destructive = false,
    this.detail,
    this.symbol,
    this.answer = MenuAnswer.ready,
    this.room = const [],
    this.lines,
  }) : submenu = null,
       body = null,
       onEnter = null,
       onExit = null;
  const GlassMenuItem.submenu(
    this.label,
    this.icon,
    this.submenu, {
    this.body,
    this.onEnter,
    this.onExit,
    this.symbol,
  }) : value = null,
       checked = null,
       detail = null,
       answer = MenuAnswer.ready,
       room = const [],
       lines = null,
       destructive = false;
  final Widget? body;
  final VoidCallback? onEnter, onExit;
  final T? value;
  final List<GlassMenuItem<T>?>? submenu;
  final String label;
  final IconData? icon;
  final WpSymbol? symbol;
  final bool? checked;
  final bool destructive;
  final String? detail;
  final MenuAnswer answer;
  final List<String> room;
  final int? lines;
}
