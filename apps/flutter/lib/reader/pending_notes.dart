import 'package:flutter/material.dart';
import '../data/offline/notes.dart';
import 'note_history.dart';
import 'components.dart';

class PendingNotes extends StatelessWidget {
  const PendingNotes(this.queue, this.name, {super.key});
  final NoteQueue queue;
  final String name;
  Future<void> recover(BuildContext context) async {
    if (!await confirmNote(
          context,
          'Recover changes for $name?',
          'An older version saved notes on this device without recording who wrote them. Recover only your own changes. This will send new notes and removals to this account. Compare edits in each book.',
          'Recover my changes',
        ) ||
        !context.mounted) {
      return;
    }
    try {
      await queue.recover();
    } catch (e) {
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
            leading: const Icon(Icons.history),
            title: const Text('Unassigned changes'),
            subtitle: const Text(
              'These changes stay on this device until you choose to recover them.',
            ),
            trailing: TextButton(
              onPressed: () => recover(context),
              child: const Text('Review'),
            ),
          ),
        if (queue.waiting.isNotEmpty)
          ListTile(
            leading: const Icon(Icons.cloud_upload_outlined),
            title: const Text('Waiting to go to your server'),
            subtitle: Text(
              queue.waiting.length == 1
                  ? '1 note'
                  : '${queue.waiting.length} notes',
            ),
            trailing: TextButton(
              onPressed: queue.reload,
              child: const Text('Send now'),
            ),
          ),
      ],
    ),
  );
}
