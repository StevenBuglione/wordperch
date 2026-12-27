import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/reader_account.dart';
import '../ui/expand_mark.dart';
import 'account_controls.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/phone_rows.dart';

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
          padding: accountInsets(context) + HeadingRoom.inset(context),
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
            trailing: const ExpandMark(),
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
