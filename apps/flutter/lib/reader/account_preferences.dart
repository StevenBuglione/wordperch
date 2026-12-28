import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/reader_account.dart';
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
    },
  );
}
