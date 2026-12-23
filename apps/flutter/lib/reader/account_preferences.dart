import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/reader_account.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'alert_controls.dart';
import 'archive_actions.dart';
import 'components.dart';
import 'forget_book.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/notifications.dart';
import 'settings/phone_choice.dart';
import 'settings/phone_rows.dart';
import 'shelves.dart';

const _routes = {
  'inbox': 'Inbox only',
  'phone': 'Phone alerts',
  'every': 'All devices',
  'off': 'Off',
};
const _hours = {
  'off': 'Off',
  '21-7': '9 PM to 7 AM',
  '22-7': '10 PM to 7 AM',
  '23-8': '11 PM to 8 AM',
};
const _retention = {
  '7': '7 days',
  '30': '30 days',
  '90': '90 days',
  '365': '1 year',
  '0': 'Forever',
};

class SyncedPreferences extends StatelessWidget {
  const SyncedPreferences(this.session, {this.voice, this.open, super.key});
  final Widget? voice;
  final BookAction? open;
  final LibrarySession session;
  @override
  Widget build(BuildContext context) {
    final account = session.account;
    return AccountPanel<Values>.list(
      voice == null
          ? context.words.settingsSectionNotifications
          : context.words.settingsSectionVoiceAsk,
      account.preferences,
      (context, values, update, refresh) {
        Future<void> save(String key, String next) => update(() async {
          final changed = await account.change(key, next);
          if (key.startsWith('notify.')) {
            await session.alerts.changed(changed);
          }
          if (key == 'library.missingVolumes') session.refresh();
          return changed;
        });

        if (voice == null && displayOf(context).mobile) {
          return PhoneNotifications(session, values, save, refresh, open: open);
        }

        Widget setting(String key, String title, Values choices) {
          final current = values[key];
          final phone = displayOf(context).mobile;
          Future<void> choose([String? picked]) async {
            final next =
                picked ??
                await showPanel<String>(
                  context,
                  Builder(
                    builder: (c) => Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        text(title, 18, bold: true, align: TextAlign.center),
                        gap(10),
                        for (final entry in choices.entries)
                          ListTile(
                            title: Text(entry.value),
                            autofocus: current == entry.key,
                            selected: current == entry.key,
                            trailing: current == entry.key
                                ? const WpGlyph(Icons.check)
                                : null,
                            onTap: () => Navigator.pop(c, entry.key),
                          ),
                      ],
                    ),
                  ),
                );
            if (!context.mounted || next == null || next == current) return;
            if (key == 'ask.keepDays' &&
                next != '0' &&
                (current == '0' ||
                    int.parse(next) < (int.tryParse(current ?? '') ?? 365))) {
              if (!await confirmChange(
                context,
                context.words.clientShortenAskHistory,
                context.words.clientOlderEntriesMayBePermanentlyRemovedAcross,
                context.words.clientChangeRetention,
              )) {
                return;
              }
            }
            await save(key, next);
          }

          final label = choices[current] ?? 'Default';
          if (phone) {
            final row = PhoneChoice(
              title,
              choices,
              current,
              choose,
              fallback: label,
            );
            return voice == null ? row : PhoneGroup([row]);
          }
          return ListTile(
            title: Text(title),
            subtitle: Text(label),
            trailing: const WpGlyph(Icons.chevron_right),
            onTap: choose,
          );
        }

        return AccountList(
          refresh,
          padding: accountInsets(context),
          children: [
            if (voice != null) ...[
              voice!,
              if (session.reader.canAsk && !session.api.isDisplay)
                setting(
                  'ask.keepDays',
                  context.words.settingsKeepAskHistory,
                  _retention,
                ),
            ] else ...[
              AccountGroup(context.words.appTabLibrary, [
                setting(
                  'library.missingVolumes',
                  'Missing volumes in a series',
                  const {'show': 'Show', 'hide': 'Hide'},
                ),
              ]),
              AccountGroup(context.words.adminUpdates, [
                setting('notify.newBooks', 'New books', _routes),
                setting('notify.xray', 'X-Ray guides', _routes),
                setting(
                  'notify.admin',
                  'Replies from the administrator',
                  _routes,
                ),
              ]),
              AccountGroup(context.words.clientInterruptions, [
                setting('notify.quiet', 'Quiet hours', _hours),
                setting('notify.whileReading', 'While reading', const {
                  'hold': 'Hold alerts',
                  'alert': 'Allow alerts',
                }),
                setting('notify.reminder', 'Daily reading reminder', const {
                  'off': 'Off',
                  '19:00': '7 PM',
                  '20:00': '8 PM',
                  '21:00': '9 PM',
                  '22:00': '10 PM',
                }),
              ]),
              AlertControls(session.alerts),
            ],
          ],
        );
      },
    );
  }
}

class YourData extends StatelessWidget {
  const YourData(this.session, {super.key});
  final LibrarySession session;
  ReaderAccount get account => session.account;
  @override
  Widget build(BuildContext context) => AccountPanel<Json>.list(
    context.words.settingsFeatureData,
    account.data,
    (context, data, update, refresh) {
      return AccountList(
        refresh,
        padding: accountInsets(context),
        children: [
          AccountGroup(context.words.clientSavedOnTheServer, [
            for (final entry in const {
              'books': 'Books',
              'notes': 'Notes',
              'highlights': 'Highlights',
              'asks': 'Question history',
            }.entries)
              SettingsItem(entry.value, value: '${data[entry.key] ?? 0}'),
          ]),
          if (!account.api.isDisplay && !displayOf(context).mobile)
            ArchiveActions(session, onChange: () => update(account.data)),
          AccountGroup(context.words.settingsSectionPrivacy, [
            if (!account.api.isDisplay)
              SettingsItem(
                context.words.settingsForgetBook,
                disclose: true,
                detail: context.words.settingsForgetBookNote,
                onTap: () async {
                  await openPreference<void>(context, ForgetBook(session));
                  if (context.mounted) await update(account.data);
                },
              ),
            SettingsItem(
              context.words.clientWhatAIHasRead,
              icon: Icons.visibility_outlined,
              disclose: true,
              onTap: () => openPreference<void>(context, ReadingLog(account)),
            ),
            if (!account.api.isDisplay && data['asks'] != 0)
              SettingsItem(
                context.words.settingsClearAskHistory,
                icon: Icons.delete_outline,
                action: SettingAction.destructive,
                onTap: () async {
                  if (await confirmChange(
                    context,
                    context.words.settingsClearAskHistoryTitle,
                    context.words.clientThisErasesSavedAskEntriesAndCompleted,
                    context.words.clientClearHistory,
                  )) {
                    await update(() async {
                      await account.clearHistory();
                      return account.data();
                    });
                  }
                },
              ),
          ]),
          if (!account.api.isDisplay && displayOf(context).mobile)
            ArchiveActions(session, onChange: () => update(account.data)),
        ],
      );
    },
  );
}

class ReadingLog extends StatelessWidget {
  const ReadingLog(this.account, {super.key});
  final ReaderAccount account;
  @override
  Widget build(BuildContext context) => AccountPanel<List<Json>>(
    context.words.clientWhatAIHasRead,
    account.log,
    (context, entries, _) {
      if (entries.isEmpty) {
        return Notice(context.words.clientNoReadingActivityFromAI);
      }
      if (displayOf(context).mobile) {
        return ListView(
          padding: accountInsets(context),
          children: [
            for (final entry in entries)
              PhoneGroup([
                SettingsItem(
                  entry['title'] as String,
                  detail: entry['feature'] as String,
                ),
              ], footer: '${entry['why']}\n${entry['read']}'),
          ],
        );
      }
      return ListView.builder(
        padding: const EdgeInsets.all(20),
        itemCount: entries.length,
        itemBuilder: (c, i) {
          final e = entries[i];
          return ExpansionTile(
            title: Text(e['title'] as String),
            subtitle: Text(e['feature'] as String),
            children: [
              ListTile(
                title: Text(e['why'] as String),
                subtitle: Text(e['read'] as String),
              ),
            ],
          );
        },
      );
    },
  );
}
