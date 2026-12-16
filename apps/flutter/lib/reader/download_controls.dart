import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/offline/downloads.dart';
import '../data/offline/saved_copy.dart';
import 'components.dart';
import 'note_history.dart';

String sizeLabel(int bytes) {
  if (bytes < 1000000) return '${(bytes ~/ 1000).clamp(1, 1000)} KB';
  final parts = bytes ~/ 100000;
  return parts % 10 == 0 ? '${parts ~/ 10} MB' : '${parts / 10} MB';
}

String entryLabel(SavedEntry e) =>
    [?e.book.author, sizeLabel(e.bytes)].join(', ');
const unsentPlace =
    "Your place here hasn't reached your server yet. It stays until it's sent.";

class KeepBook extends StatefulWidget {
  const KeepBook(this.downloads, this.book, {super.key});
  final Downloads downloads;
  final CatalogBook book;
  @override
  State<KeepBook> createState() => _KeepBook();
}

class _KeepBook extends State<KeepBook> {
  late var entries = widget.downloads.books.list();
  double? progress;
  String? message;

  Future<void> change(bool keep) async {
    if (progress != null) return;
    setState(() {
      progress = 0;
      message = null;
    });
    final pixels =
        MediaQuery.sizeOf(context).width *
        MediaQuery.devicePixelRatioOf(context);
    try {
      if (keep) {
        await widget.downloads.save(widget.book, pixels, (v) {
          if (mounted) setState(() => progress = v);
        });
      } else {
        message = await widget.downloads.books.remove(widget.book.id) == 0
            ? 'Removed from this device.'
            : unsentPlace;
      }
    } on ApiFailure catch (e) {
      message = switch (e.code) {
        'scan' =>
          "A scanned PDF can't be saved for offline reading yet. Open it while connected to your server.",
        'saved_change' => unsentPlace,
        _ =>
          "It couldn't be saved. Check the connection to your server and try again.",
      };
    } catch (_) {
      message =
          'This device has no room for it. Remove a saved book and try again.';
    } finally {
      if (mounted) {
        setState(() {
          progress = null;
          entries = widget.downloads.books.list();
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: entries,
    builder: (c, s) {
      if (!s.hasData) return const SizedBox.shrink();
      final saved = s.data!
          .where((e) => e.id == widget.book.id && !e.automatic)
          .firstOrNull;
      if (!widget.downloads.allowed && saved == null) {
        return const SizedBox.shrink();
      }
      final label = progress != null
          ? 'Saving… ${(100 * progress!).floor()}%'
          : message ??
                (saved != null
                    ? 'Available offline. Uses ${sizeLabel(saved.bytes)} here.'
                    : 'Read without your server.');
      return SwitchListTile.adaptive(
        contentPadding: EdgeInsets.zero,
        title: const Text('Keep on this device'),
        subtitle: Text(label),
        value: saved != null || progress != null,
        onChanged: progress == null ? change : null,
      );
    },
  );
}

class SavedSettings extends StatefulWidget {
  const SavedSettings(this.downloads, {super.key});
  final Downloads downloads;
  @override
  State<SavedSettings> createState() => _SavedSettings();
}

class _SavedSettings extends State<SavedSettings> {
  late var saved = widget.downloads.books.list();
  void refresh() {
    if (mounted) setState(() => saved = widget.downloads.books.list());
  }

  Future<void> remove([SavedEntry? entry]) async {
    if (!await confirmNote(
          context,
          entry == null
              ? 'Remove downloads from this device?'
              : 'Remove ${entry.book.title} from this device?',
          entry == null
              ? "Books stay on your server and in your library, with your places and notes. A place read here that hasn't reached your server yet stays until it's sent."
              : 'It stays on your server and in your library. Your place and notes are kept.',
          'Remove',
        ) ||
        !mounted) {
      return;
    }
    try {
      final stayed = await widget.downloads.books.remove(entry?.id);
      if (stayed > 0 && mounted) toast(context, unsentPlace);
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    refresh();
  }

  @override
  Widget build(BuildContext context) => Subpage(
    'Saved books',
    Pending(saved, (entries) {
      final waiting = entries.where((e) => e.waiting).length;
      final total = entries.fold(0, (int n, e) => n + e.bytes);
      return Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: ListView(
            padding: const EdgeInsets.all(18),
            children: [
              ListTile(
                title: const Text('Downloads'),
                subtitle: Text(
                  entries.isEmpty
                      ? "Turn on Keep on this device in a book's Details to read it without your server."
                      : '${sizeLabel(total)} used.',
                ),
              ),
              if (entries.isNotEmpty)
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton(
                    onPressed: () => remove(),
                    child: const Text('Remove downloads'),
                  ),
                ),
              if (waiting > 0)
                ListTile(
                  title: const Text('Waiting to go to your server'),
                  subtitle: Text(waiting == 1 ? '1 place' : '$waiting places'),
                  trailing: TextButton(
                    onPressed: () async {
                      await widget.downloads.sendPlaces();
                      refresh();
                    },
                    child: const Text('Send now'),
                  ),
                ),
              for (final entry in entries.where((e) => !e.automatic))
                ListTile(
                  title: Text(entry.book.title),
                  subtitle: Text(entryLabel(entry)),
                  trailing: TextButton(
                    onPressed: () => remove(entry),
                    child: const Text('Remove'),
                  ),
                ),
              for (final entry in entries.where((e) => e.automatic))
                ListTile(
                  title: Text(entry.book.title),
                  subtitle: const Text(
                    'Reading now. This chapter and the next are kept automatically.',
                  ),
                  trailing: Text(sizeLabel(entry.bytes)),
                ),
            ],
          ),
        ),
      );
    }, retry: refresh),
  );
}
