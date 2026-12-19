import 'package:flutter/material.dart';

import '../data/offline/notes.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'note_history.dart';

class PendingNotes extends StatelessWidget {
  const PendingNotes(this.queue, this.name, {super.key});
  final NoteQueue queue;
  final String name;
  Future<void> recover(BuildContext context) async {
    if (!await confirmNote(
          context,
          'Recover changes for $name?',
          context.words.settingsRecoverBody,
          context.words.settingsRecoverAction,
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
    builder: (context, _) => Column(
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
            leading: const Icon(Icons.cloud_upload_outlined),
            title: Text(context.words.settingsWaitingToSend),
            subtitle: Text(
              queue.waiting.length == 1
                  ? context.words.client1Note
                  : '${queue.waiting.length} notes',
            ),
            trailing: TextButton(
              onPressed: queue.reload,
              child: Text(context.words.settingsSendNow),
            ),
          ),
      ],
    ),
  );
}
