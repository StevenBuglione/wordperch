import 'package:material_ui/material_ui.dart';

import '../data/reader_account.dart';
import '../domain/personalization.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'destinations.dart';
import 'device_style.dart';
import 'home_settings.dart';
import 'i18n/language.dart';
import 'i18n/language_picker.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/phone_choice.dart';
import 'settings/phone_rows.dart';

class TabSettings extends StatelessWidget {
  const TabSettings({required this.chats, this.account, super.key});
  final bool chats;
  final ReaderAccount? account;
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final words = context.words;
    final prefs = style.settings.chrome;
    final phone = displayOf(context).mobile;
    void save(String key, Object value) =>
        style.change((s) => s.setChrome(s.chrome.change(key, value)));
    Widget toggle(String field, String label) {
      final enabled = prefs.enabled(
        field,
        fallback:
            field != 'libraryTabs' &&
            (phone ? field != 'ask' : field != 'resume'),
      );
      void change(bool value) => save(field, value);
      return phone
          ? PhoneToggle(label, enabled, change)
          : SwitchListTile(
              value: enabled,
              title: Text(label),
              onChanged: change,
            );
    }

    final start = Destination.byId(prefs.start);
    void arrange() => showPage<void>(context, _ArrangeTabs(chats));
    void home() => showPage<void>(
      context,
      const HomeSettings(),
      location: const ReaderLocation(['settings', 'home'], 'Home'),
    );
    if (phone) {
      return PhoneSettingsPage(words.settingsSectionPersonalize, [
        PhoneGroup([
          if (account case final account?) LanguagePicker(account),
          PhoneRow(
            words.settingsHome,
            value: words.settingsRowOrder,
            onTap: home,
          ),
        ]),
        PhoneGroup(title: words.settingsNavigation, [
          PhoneChoice(
            words.settingsOpenOn,
            {
              for (final key in Personalization.starts)
                key: Destination.byId(key).title(words),
            },
            prefs.start,
            (id) => save('start', id),
          ),
          toggle('labels', words.settingsShowLabels),
          PhoneRow(words.settingsArrangeTabs, onTap: arrange),
          toggle('resume', words.settingsResumeTab),
          if (prefs.enabled('resume') && chats)
            toggle('ask', words.settingsAskBesideResume),
        ]),
        PhoneGroup([toggle('ambient', words.settingsAmbientColors)]),
      ]);
    }
    return Subpage(
      flows: true,
      words.settingsSectionPersonalize,
      ListView(
        padding: flowInsets(
          context,
          const EdgeInsets.symmetric(vertical: 18, horizontal: 16),
        ),
        children: [
          if (account case final account?) LanguagePicker(account),
          ListTile(
            title: Text(words.settingsHome),
            subtitle: Text(words.settingsRowOrder),
            trailing: const WpGlyph(Icons.chevron_right),
            onTap: home,
          ),
          ListTile(
            title: Text(
              words.settingsNavigation,
              style: Theme.of(context).textTheme.titleLarge,
            ),
          ),
          ListTile(
            title: Text(words.settingsOpenOn),
            subtitle: Text(start.title(words)),
            trailing: const WpGlyph(Icons.chevron_right),
            onTap: () async {
              final selected = await showPanel<String>(
                context,
                Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    for (final key in Personalization.starts)
                      ListTile(
                        title: Text(Destination.byId(key).title(words)),
                        trailing: key == prefs.start
                            ? const WpGlyph(Icons.check)
                            : null,
                        onTap: () => Navigator.pop(context, key),
                      ),
                  ],
                ),
              );
              if (selected != null && context.mounted) save('start', selected);
            },
          ),
          toggle('labels', words.settingsShowLabels),
          ListTile(
            title: Text(words.settingsArrangeTabs),
            trailing: const WpGlyph(Icons.chevron_right),
            onTap: arrange,
          ),
          toggle('libraryTabs', words.settingsSeriesAuthorsTabs),
          if (chats) toggle('ask', words.settingsAskShortcut),
          toggle('ambient', words.settingsAmbientColors),
        ],
      ),
    );
  }
}

class _ArrangeTabs extends StatelessWidget {
  const _ArrangeTabs(this.chats);
  final bool chats;

  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final phone = displayOf(context).mobile;
    final words = context.words;
    final tabs = Destination.visible(
      style.settings.chrome,
      phone: phone,
      chats: chats,
    );
    void move(int index, int by) => style.change(
      (s) => s.setChrome(s.chrome.move(index, by, phone: phone, chats: chats)),
    );
    void restore() =>
        style.change((s) => s.setChrome(s.chrome.change('order', <String>[])));
    if (phone) {
      return PhoneSettingsPage(words.settingsArrangeTabs, [
        PhoneGroup([
          ReorderableListView(
            shrinkWrap: true,
            primary: false,
            physics: const NeverScrollableScrollPhysics(),
            buildDefaultDragHandles: false,
            onReorderItem: (from, to) => move(from, to - from),
            children: [
              for (final (i, tab) in tabs.indexed)
                ReorderableDragStartListener(
                  key: ValueKey(tab),
                  index: i,
                  child: Row(
                    children: [
                      Expanded(
                        child: PhoneRow(
                          tab.title(words),
                          leading: WpGlyph(tab.icon, size: 24),
                          disclosure: false,
                        ),
                      ),
                      Padding(
                        padding: const EdgeInsetsDirectional.only(end: 20),
                        child: WpGlyph(
                          Icons.drag_handle,
                          color: Tones.of(context).secondary,
                        ),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        ]),
        PhoneGroup([
          SettingsItem(
            words.settingsRestoreTabOrder,
            action: SettingAction.perform,
            onTap: restore,
          ),
        ]),
      ]);
    }
    return PreferencePage(
      words.settingsArrangeTabs,
      ListView(
        padding: flowInsets(
          context,
          const EdgeInsets.symmetric(horizontal: 16, vertical: 20),
        ),
        children: [
          for (final (i, tab) in tabs.indexed)
            ListTile(
              key: ValueKey(tab),
              leading: WpGlyph(tab.icon),
              title: Text(tab.title(words)),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  IconButton(
                    tooltip: words.settingsMoveTabLeft(tab.title(words)),
                    icon: const WpGlyph(Icons.arrow_back),
                    onPressed: i > 0 ? () => move(i, -1) : null,
                  ),
                  IconButton(
                    tooltip: words.settingsMoveTabRight(tab.title(words)),
                    icon: const WpGlyph(Icons.arrow_forward),
                    onPressed: i < tabs.length - 1 ? () => move(i, 1) : null,
                  ),
                ],
              ),
            ),
          TextButton(
            onPressed: restore,
            child: Text(words.settingsRestoreTabOrder),
          ),
        ],
      ),
    );
  }
}
