import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/settings_map.dart';
import '../account_controls.dart';
import '../archive_actions.dart';
import '../forget_book.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../pending_notes.dart';
import 'ask_history.dart';
import 'heading.dart';
import 'item.dart';
import 'phone_rows.dart';

class PhoneDataPage extends StatelessWidget {
  const PhoneDataPage(this.session, {super.key});
  final LibrarySession session;

  @override
  Widget build(BuildContext context) {
    final account = session.account;
    return AccountPanel<Json>.list(
      context.words.settingsFeatureData,
      account.data,
      (context, data, update, refresh) {
        final w = context.words;
        Future<void> reload() => update(account.data);
        return AccountList(
          refresh,
          padding: accountInsets(context),
          children: [
            PhoneGroup([
              for (final (key, label) in [
                ('books', w.adminStatBooks),
                ('notes', w.settingsNotes),
                ('highlights', w.settingsHighlights),
                ('asks', w.phoneAskHistory),
              ])
                PhoneRow(label, value: '${data[key] ?? 0}'),
            ], title: w.clientSavedOnTheServer),
            if (session.notes.queue case final queue?)
              PendingNotes(queue, session.reader.name),
            ArchiveActions(
              session,
              key: const ValueKey(PhoneSetting.exportAndImport),
              includeDelete: false,
              onChange: reload,
            ),
            PhoneGroup([
              PhoneRow(
                w.settingsForgetBook,
                key: const ValueKey(PhoneSetting.forgetBook),
                onTap: () async {
                  await openPreference<void>(context, ForgetBook(session));
                  if (context.mounted) await reload();
                },
              ),
            ], footer: w.settingsForgetBookNote),
            if (session.reader.canAsk)
              AskHistoryKept(
                account,
                key: const ValueKey(PhoneSetting.keepAskHistory),
              ),
            if (data['asks'] is int && data['asks'] != 0)
              PhoneGroup([
                SettingsItem(
                  w.settingsClearAskHistory,
                  key: const ValueKey(PhoneSetting.clearAskHistory),
                  action: SettingAction.destructive,
                  onTap: () async {
                    if (await confirmChange(
                      context,
                      (w) => w.settingsClearAskHistoryTitle,
                      (w) => w.clientThisErasesSavedAskEntriesAndCompleted,
                      (w) => w.clientClearHistory,
                    )) {
                      await update(() async {
                        await account.clearHistory();
                        return account.data();
                      });
                    }
                  },
                ),
              ]),
            ArchiveActions(
              session,
              key: const ValueKey(PhoneSetting.deleteProfile),
              includeFiles: false,
            ),
          ],
        );
      },
    );
  }
}
