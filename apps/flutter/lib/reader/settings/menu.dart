import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';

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
    final account = sections.where((s) => s.id == 'account').firstOrNull;
    final phone = selected == null;
    int groupFor(String id) => switch (id) {
      'activity' => 0,
      'reading' || 'personalize' || 'accessibility' => 1,
      'intelligence' || 'voice' || 'notes' || 'xray' => 2,
      'devices' || 'library' || 'connections' || 'admin' => 4,
      'about' => 5,
      _ => 3,
    };
    final groups = <int, List<SettingsSection>>{};
    if (phone) {
      for (final section in sections) {
        if (section.id == 'account') continue;
        (groups[groupFor(section.id)] ??= []).add(section);
      }
    }
    final avatar = Row(
      children: [
        CircleAvatar(
          radius: phone ? 27 : 22,
          backgroundColor: tones.surface(context),
          child: text(
            name.trim().characters.firstOrNull?.toUpperCase() ?? '',
            phone ? 20 : 16,
            bold: true,
          ),
        ),
        const SizedBox(width: 14),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(name, phone ? 18 : 16, bold: true, lines: 1),
              gap(2),
              text(
                phone ? w.settingsAccount : w.settingsYourKavitaAccount,
                phone ? 13 : 12,
                color: muted,
                lines: 2,
              ),
            ],
          ),
        ),
        if (phone)
          WpGlyph(Icons.chevron_right, size: 18, color: tones.secondary),
      ],
    );
    final shape = RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(16),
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
              constraints: BoxConstraints(
                minHeight: tv
                    ? 62
                    : phone
                    ? 52
                    : 42,
              ),
              padding: EdgeInsets.symmetric(
                horizontal: phone ? 16 : 12,
                vertical: 6,
              ),
              child: Row(
                children: [
                  if (phone)
                    Container(
                      width: 32,
                      height: 32,
                      decoration: pane(
                        fill: tones.surface(context),
                        radius: 10,
                      ),
                      child: WpGlyph(item.icon, size: 19, color: tones.ink),
                    )
                  else
                    WpGlyph(item.icon, size: tv ? 28 : 18, color: tones.ink),
                  SizedBox(width: tv ? 18 : 12),
                  Expanded(
                    child: Wrap(
                      alignment: WrapAlignment.spaceBetween,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      spacing: 12,
                      runSpacing: 2,
                      children: [
                        text(
                          item.title,
                          tv
                              ? 25
                              : phone
                              ? 17
                              : 16,
                          tracking: phone ? -.32 : 0,
                          bold: active,
                        ),
                        if (phone && item.summary.isNotEmpty)
                          text(
                            item.summary,
                            15,
                            tracking: -.24,
                            color: muted,
                            lines: 2,
                          ),
                      ],
                    ),
                  ),
                  if (phone) const SizedBox(width: 6),
                  if (phone)
                    WpGlyph(
                      Icons.chevron_right,
                      size: 18,
                      color: tones.secondary,
                    ),
                ],
              ),
            ),
          ),
        ),
      );
    }

    Widget group(Iterable<SettingsSection> rows) => Padding(
      padding: const EdgeInsets.only(bottom: 15),
      child: Material(
        color: tones.raised,
        shape: shape,
        clipBehavior: Clip.antiAlias,
        child: Column(
          children: [
            for (final (i, item) in rows.indexed) ...[
              if (i > 0) Divider(height: 1, indent: 58, color: tones.control),
              tile(item),
            ],
          ],
        ),
      ),
    );
    return SingleChildScrollView(
      padding: EdgeInsets.fromLTRB(
        phone ? 20 : 0,
        phone ? 2 : 0,
        phone ? 20 : 0,
        24 + (phone ? MediaQuery.paddingOf(context).bottom : 0),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (phone) ...[
            if (account != null) ...[
              Material(
                shape: shape,
                color: tones.raised,
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: () => select(account),
                  child: Padding(
                    padding: const EdgeInsets.all(15),
                    child: avatar,
                  ),
                ),
              ),
              gap(15),
            ],
            for (final key in groups.keys.toList()..sort()) group(groups[key]!),
          ] else ...[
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
        ],
      ),
    );
  }
}
