import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../primary_bar.dart';
import 'heading.dart';
import 'phone_rows.dart';

class SettingsSection {
  const SettingsSection(
    this.id,
    this.title,
    this.icon,
    this.page, {
    this.summary = '',
    this.location,
    this.external = false,
  });
  final String id, title, summary;
  final IconData icon;
  final Widget page;
  final ReaderLocation? location;
  final bool external;
}

class SettingsMenu extends StatelessWidget {
  const SettingsMenu(
    this.sections,
    this.name, {
    required this.selected,
    required this.select,
    super.key,
  });
  final List<SettingsSection> sections;
  final String name;
  final String? selected;
  final void Function(SettingsSection section, {bool preview}) select;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tv = displayOf(context).couch;
    final tones = Tones.of(context);
    if (selected == null) return phoneMenu(context);
    final avatar = Row(
      children: [
        CircleAvatar(
          radius: 22,
          backgroundColor: tones.surface(context),
          child: text(
            name.trim().characters.firstOrNull?.toUpperCase() ?? '',
            16,
            bold: true,
          ),
        ),
        const SizedBox(width: 14),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(name, 16, bold: true, lines: 1),
              gap(2),
              text(w.settingsYourKavitaAccount, 12, color: muted, lines: 2),
            ],
          ),
        ),
      ],
    );
    Widget tile(SettingsSection item) {
      final active = selected == item.id;
      return Semantics(
        button: true,
        selected: active,
        child: Material(
          color: active ? tones.ink.withValues(alpha: .16) : Colors.transparent,
          borderRadius: BorderRadius.circular(tv ? 15 : 9),
          child: InkWell(
            autofocus: tv && active,
            onFocusChange: tv
                ? (focus) {
                    if (focus) select(item, preview: true);
                  }
                : null,
            onTap: () => select(item),
            focusColor: tones.ink.withValues(alpha: .22),
            borderRadius: BorderRadius.circular(tv ? 15 : 9),
            child: Container(
              constraints: BoxConstraints(minHeight: tv ? 62 : 42),
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
              child: Row(
                children: [
                  WpGlyph(item.icon, size: tv ? 28 : 18, color: tones.ink),
                  SizedBox(width: tv ? 18 : 12),
                  Expanded(child: text(item.title, tv ? 25 : 16, bold: active)),
                ],
              ),
            ),
          ),
        ),
      );
    }

    return SingleChildScrollView(
      padding: const EdgeInsets.only(bottom: 24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!tv)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 6, 8, 16),
              child: avatar,
            ),
          for (final item in sections)
            Padding(
              padding: const EdgeInsets.only(bottom: 3),
              child: tile(item),
            ),
        ],
      ),
    );
  }

  Widget phoneMenu(BuildContext context) {
    final sheet = ModalRoute.of(context) is ModalBottomSheetRoute;
    final account = sections.where((i) => i.id == 'account').firstOrNull;
    final groups = <int, List<Widget>>{};
    for (final item in sections) {
      if (item.id == 'account') continue;
      final group = switch (item.id) {
        'activity' => 0,
        'reading' || 'personalize' || 'accessibility' => 1,
        'intelligence' || 'voice' || 'notes' || 'xray' => 2,
        'devices' || 'library' || 'connections' || 'admin' => 4,
        'about' => 5,
        _ => 3,
      };
      final value = switch (item.id) {
        'activity' ||
        'reading' ||
        'notes' ||
        'library' ||
        'devices' ||
        'connections' ||
        'about' => item.summary,
        _ => null,
      };
      (groups[group] ??= []).add(
        PhoneRow(
          item.title,
          leading: _CategoryIcon(item),
          value: value,
          onTap: () => select(item),
        ),
      );
    }
    return PhoneSettingsPage(context.words.settingsTitle, [
      if (account != null)
        PhoneGroup([
          PhoneRow(
            name,
            emphasis: true,
            leading: ExcludeSemantics(child: AccountPortrait(name, 58)),
            subtitle: context.words.settingsYourKavitaAccount,
            onTap: () => select(account),
          ),
        ], elevated: sheet),
      for (final group in groups.keys.toList()..sort())
        PhoneGroup(groups[group]!, indent: 62, elevated: sheet),
    ], sheet: sheet);
  }
}

class _CategoryIcon extends StatelessWidget {
  const _CategoryIcon(this.item);
  final SettingsSection item;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final color = Color(switch (item.id) {
      'reading' => 0xffff8b12,
      'activity' => 0xff28b856,
      'personalize' => 0xff5856d6,
      'accessibility' || 'privacy' => 0xff087fff,
      'intelligence' => 0xff9b50ed,
      'voice' => 0xffef3261,
      'xray' => 0xff00a5b9,
      'notes' => 0xffe8aa00,
      'notifications' => 0xffff3c32,
      'connections' => 0xff34b781,
      'devices' => 0xff3979ea,
      _ => 0xff787880,
    });
    return ExcludeSemantics(
      child: Container(
        width: 30,
        height: 30,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(8),
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: tone == Tones.contrast
                ? [tone.canvas, tone.canvas]
                : [Color.lerp(color, Colors.white, .14)!, color],
          ),
        ),
        child: WpGlyph(item.icon, size: 20, color: Colors.white),
      ),
    );
  }
}
