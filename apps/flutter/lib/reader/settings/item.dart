import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import 'phone_rows.dart';

enum SettingAction { open, perform, destructive }

class SettingsItem extends StatelessWidget {
  const SettingsItem(
    this.title, {
    this.detail,
    this.value,
    this.onTap,
    this.icon,
    this.disclose = false,
    this.action = SettingAction.open,
    super.key,
  });

  final String title;
  final String? detail, value;
  final VoidCallback? onTap;
  final IconData? icon;
  final bool disclose;
  final SettingAction action;

  @override
  Widget build(BuildContext context) {
    if (displayOf(context).mobile) {
      final tone = Tones.of(context);
      final tint = switch (action) {
        SettingAction.open => null,
        SettingAction.perform => tone.accent,
        SettingAction.destructive =>
          tone == Tones.contrast
              ? tone.ink
              : tone == Tones.paper
              ? const Color(0xffba1a1a)
              : const Color(0xffff6961),
      };
      return PhoneRow(
        title,
        value: value,
        subtitle: detail,
        tint: onTap == null && tint != null ? tone.secondary : tint,
        disclosure: action == SettingAction.open,
        onTap: onTap,
      );
    }
    return ListTile(
      leading: icon == null ? null : WpGlyph(icon!),
      title: Text(title),
      subtitle: detail == null ? null : Text(detail!),
      trailing: value != null
          ? Text(value!)
          : disclose
          ? const WpGlyph(Icons.chevron_right)
          : null,
      onTap: onTap,
    );
  }
}

class SettingsSwitch extends StatelessWidget {
  const SettingsSwitch(
    this.title,
    this.value,
    this.change, {
    this.detail,
    super.key,
  });
  final String title;
  final String? detail;
  final bool value;
  final ValueChanged<bool>? change;

  @override
  Widget build(BuildContext context) => displayOf(context).mobile
      ? PhoneToggle(title, value, change, subtitle: detail)
      : SwitchListTile(
          title: Text(title),
          subtitle: detail == null ? null : Text(detail!),
          value: value,
          onChanged: change,
        );
}

class SettingsList extends StatelessWidget {
  const SettingsList(this.rows, {this.title, this.note, super.key});
  final List<Widget> rows;
  final String? title, note;

  @override
  Widget build(BuildContext context) {
    if (rows.isEmpty) return const SizedBox.shrink();
    if (displayOf(context).mobile) {
      return PhoneGroup(rows, title: title, footer: note);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (title case final name?)
          Semantics(
            header: true,
            child: ListTile(
              title: Text(name),
              subtitle: note == null ? null : Text(note!),
            ),
          ),
        ...rows,
      ],
    );
  }
}
