import 'package:material_ui/material_ui.dart';

import '../domain/home_rows.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/phone_choice.dart';
import 'settings/phone_rows.dart';

class HomeSettings extends StatelessWidget {
  const HomeSettings({super.key});
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final rows = style.settings.homeRows;
    final words = context.words;
    String label(String key) => switch (key) {
      'catchup' => words.appRowCatchup,
      'also' => words.appRowAlso,
      'upnext' => words.appRowUpnext,
      'borrowed' => words.appRowBorrowed,
      'recent' => words.appRowRecent,
      'series' => words.appRowSeries,
      'authors' => words.appRowAuthors,
      'short' => words.appRowShort,
      'shelf' => words.appRowShelf,
      'because' => words.appRowBecause,
      'season' => words.appRowSeason,
      _ => key,
    };
    void save(HomeRows next) => style.change((s) => s.setHomeRows(next));
    final tv = displayOf(context).couch;
    if (displayOf(context).mobile) {
      return PhoneSettingsPage(words.settingsHome, [
        PhoneGroup(footer: words.settingsHomeRowsNoteDevice, [
          for (final row in rows.visible.entries)
            PhoneToggle(
              label(row.key),
              row.value,
              (v) => save(rows.show(row.key, v)),
              key: ValueKey(row.key),
            ),
        ]),
        PhoneGroup(
          title: words.settingsRowOrder,
          [
            PhoneChoice(
              words.settingsPutFirst,
              {for (final key in rows.visible.keys) key: label(key)},
              rows.visible.keys.firstOrNull,
              (v) => save(rows.first(v)),
              help: words.settingsRowOrderNote,
            ),
            SettingsItem(
              words.settingsUsualOrder,
              action: SettingAction.perform,
              onTap: () => save(HomeRows.read(null)),
            ),
          ],
          footer: rows.shown.isEmpty
              ? words.settingsNoRows
              : rows.shown.map(label).join(', '),
        ),
      ]);
    }
    return Subpage(
      flows: true,
      context.words.settingsHome,
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: tv ? 990 : 720),
          child: ListView(
            padding: flowInsets(
              context,
              const EdgeInsets.symmetric(horizontal: 20, vertical: 8),
            ),
            children: [
              ListTile(
                subtitle: Text(
                  tv
                      ? words.settingsHomeRowsNoteTv
                      : words.settingsHomeRowsNoteDevice,
                ),
              ),
              for (final row in rows.visible.entries)
                SwitchListTile(
                  key: ValueKey(row.key),
                  title: Text(label(row.key)),
                  value: row.value,
                  onChanged: (v) => save(rows.show(row.key, v)),
                ),
              ListTile(
                title: Text(context.words.settingsRowOrder),
                subtitle: Text(
                  rows.shown.isEmpty
                      ? context.words.settingsNoRows
                      : rows.shown.map(label).join(', '),
                ),
                trailing: const WpGlyph(Icons.chevron_right),
                onTap: () async {
                  final selected = await showPanel<String>(
                    context,
                    Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        ListTile(
                          title: Text(context.words.settingsPutFirst),
                          subtitle: Text(context.words.settingsRowOrderNote),
                        ),
                        for (final id in rows.visible.keys)
                          ListTile(
                            title: Text(label(id)),
                            trailing: id == rows.visible.keys.first
                                ? const WpGlyph(Icons.check)
                                : null,
                            onTap: () => Navigator.pop(context, id),
                          ),
                      ],
                    ),
                  );
                  if (selected != null && context.mounted) {
                    save(rows.first(selected));
                  }
                },
              ),
              ListTile(
                title: Text(context.words.settingsUsualOrder),
                trailing: Text(context.words.settingsReset),
                onTap: () => save(HomeRows.read(null)),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
