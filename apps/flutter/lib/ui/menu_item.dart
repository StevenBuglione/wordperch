import 'package:material_ui/material_ui.dart';

import 'wp_symbol.dart';

class GlassMenuItem<T> {
  const GlassMenuItem(
    this.value,
    this.label,
    this.icon, {
    this.checked,
    this.destructive = false,
    this.detail,
    this.symbol,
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
}
