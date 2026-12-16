import 'intelligence/departure.dart';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/device_picker.dart'
    if (dart.library.js_interop) '../data/web_picker.dart'
    as picker;
import '../data/offline/platform_store.dart';
import '../data/offline/storage.dart';
import '../data/reader_exports.dart';
import '../domain/import_report.dart';
import 'account_controls.dart';
import 'components.dart';
import 'export_page.dart';
import 'library_session.dart';
import 'session_host.dart';

class ArchiveActions extends StatefulWidget {
  const ArchiveActions(this.session, {this.onChange, super.key});
  final Future<void> Function()? onChange;
  final LibrarySession session;
  @override
  State<ArchiveActions> createState() => _ArchiveActions();
}

class _ArchiveActions extends State<ArchiveActions> {
  bool busy = false;
  String? message;

  Future<void> restore() async {
    if (busy) return;
    setState(() {
      busy = true;
      message = null;
    });
    try {
      final file = await picker.pickArchive();
      if (!mounted || file == null) return;
      final result = await ReaderExports(widget.session.api).restore(file);
      if (!mounted) return;
      message = importReport(result);
      widget.session.refresh();
      await widget.onChange?.call();
    } catch (e) {
      message = switch (e) {
        ApiFailure(code: 'invalid_archive') =>
          'That isn’t a WordPerch export. Choose wordperch.json or the ZIP you exported.',
        ApiFailure(status: 413) => 'Choose an export up to 32 MB.',
        _ => humanError(e),
      };
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> remove() async {
    if (busy ||
        !await reviewOnExit(context, widget.session, Departure.delete) ||
        !mounted ||
        !await confirmChange(
          context,
          'Delete your profile?',
          'Your notes, reading history, private summaries, schedules and paired TVs are removed. You’re signed out everywhere. Your Kavita account and every book stay as they are.',
          'Delete',
        ) ||
        !mounted) {
      return;
    }
    setState(() => busy = true);
    try {
      await widget.session.api.deleteProfile();
      await widget.session.alerts.forget(revoked: true);
      if (platformStore() case final store?) await rememberOwner(store, null);
      if (mounted) SessionHost.finish(context);
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (widget.session.api.isDisplay || widget.session.offline) {
      return const SizedBox.shrink();
    }
    return Column(
      children: [
        ListTile(
          leading: const Icon(Icons.file_download_outlined),
          title: const Text('Export your data'),
          subtitle: const Text(
            'Download everything in one ZIP or choose a format and what to include.',
          ),
          onTap: busy
              ? null
              : () => showPage<void>(
                  context,
                  ExportPage(widget.session.api),
                  location: const ReaderLocation(['export'], 'Export'),
                ),
        ),
        if (widget.session.reader.permissions['upload'] != false)
          ListTile(
            leading: const Icon(Icons.upload_file_outlined),
            title: const Text('Import a WordPerch export'),
            subtitle: const Text(
              'Puts back notes, bookmarks, places and marks. Nothing already here changes.',
            ),
            onTap: busy ? null : restore,
          ),
        if (busy) const LinearProgressIndicator(),
        if (message != null)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.all(18),
              child: Text(message!),
            ),
          ),
        ListTile(
          leading: const Icon(Icons.person_remove_outlined),
          title: const Text('Delete my profile'),
          subtitle: const Text('Review what will be deleted.'),
          onTap: busy ? null : remove,
        ),
      ],
    );
  }
}
