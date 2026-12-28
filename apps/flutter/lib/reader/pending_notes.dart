import 'package:material_ui/material_ui.dart';

import '../data/offline/notes.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'note_history.dart';
import 'settings/item.dart';
import 'settings/phone_rows.dart';

class PendingNotes extends StatelessWidget {
  const PendingNotes(this.queue, this.name, {super.key});
  final NoteQueue queue;
  final String name;
  Future<void> recover(BuildContext context) async {
    if (!await confirmNote(
          context,
          (w) => w.settingsRecoverTitle(name),
          (w) => w.settingsRecoverBody,
          (w) => w.settingsRecoverAction,
        ) ||
        !context.mounted) {
      return;
    }
    try {
      await queue.recover();
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) => StreamBuilder<void>(
    stream: queue.events,
    builder: (context, _) {
      final w = context.words;
      final waiting = w.settingsNotesCount(
        queue.waiting.length,
        queue.waiting.length,
      );
      if (displayOf(context).mobile) {
        return Column(
          children: [
            if (queue.legacy.items.isNotEmpty)
              PhoneGroup([
                PhoneRow(
                  w.settingsUnassignedChanges,
                  subtitle: w.settingsUnassignedNote,
                ),
                SettingsItem(
                  w.notesReview,
                  action: SettingAction.perform,
                  onTap: () => recover(context),
                ),
              ]),
            if (queue.waiting.isNotEmpty)
              PhoneGroup(key: const ValueKey('waiting'), [
                PhoneRow(w.settingsWaitingToSend, value: waiting),
                SettingsItem(
                  w.settingsSendNow,
                  action: SettingAction.perform,
                  onTap: queue.reload,
                ),
              ]),
          ],
        );
      }
      return Column(
        children: [
          if (queue.legacy.items.isNotEmpty)
            ListTile(
              leading: const WpGlyph(Icons.history),
              title: Text(context.words.settingsUnassignedChanges),
              subtitle: Text(context.words.settingsUnassignedNote),
              trailing: TextButton(
                onPressed: () => recover(context),
                child: Text(context.words.notesReview),
              ),
            ),
          if (queue.waiting.isNotEmpty)
            ListTile(
              key: const ValueKey('waiting'),
              leading: const WpGlyph(Icons.cloud_upload_outlined),
              title: Text(context.words.settingsWaitingToSend),
              subtitle: Text(waiting),
              trailing: TextButton(
                onPressed: queue.reload,
                child: Text(context.words.settingsSendNow),
              ),
            ),
        ],
      );
    },
  );
}
