import 'package:material_ui/material_ui.dart';

class GlassMenuItem<T> {
  const GlassMenuItem(
    this.value,
    this.label,
    this.icon, {
    this.checked,
    this.destructive = false,
    this.detail,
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
  final bool? checked;
  final bool destructive;
  final String? detail;
}
