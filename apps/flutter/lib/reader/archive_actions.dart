import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/device_picker.dart'
    if (dart.library.js_interop) '../data/web_picker.dart'
    as picker;
import '../data/offline/platform_store.dart';
import '../data/offline/storage.dart';
import '../data/reader_exports.dart';
import '../domain/import_report.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'components.dart';
import 'export_page.dart';
import 'i18n/language.dart';
import 'intelligence/departure.dart';
import 'library_session.dart';
import 'session_host.dart';

class ArchiveActions extends StatefulWidget {
  const ArchiveActions(
    this.session, {
    this.onChange,
    this.includeFiles = true,
    this.includeDelete = true,
    super.key,
  });
  final Future<void> Function()? onChange;
  final LibrarySession session;
  final bool includeFiles, includeDelete;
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
    } on Object catch (e) {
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
          context.words.settingsDeleteProfileTitle,
          context.words.settingsDeleteProfileBody,
          context.words.settingsDelete,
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
    } on Object catch (e) {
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
        if (widget.includeFiles)
          ListTile(
            leading: const WpGlyph(Icons.file_download_outlined),
            title: Text(context.words.settingsExportData),
            subtitle: Text(context.words.settingsExportDataNote),
            onTap: busy
                ? null
                : () => showPage<void>(
                    context,
                    ExportPage(widget.session.api),
                    location: const ReaderLocation(['export'], 'Export'),
                  ),
          ),
        if (widget.includeFiles &&
            widget.session.reader.permissions['upload'] != false)
          ListTile(
            leading: const Icon(Icons.upload_file_outlined),
            title: Text(context.words.settingsImportExport),
            subtitle: Text(context.words.settingsImportNote),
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
        if (widget.includeDelete)
          ListTile(
            leading: const Icon(Icons.person_remove_outlined),
            title: Text(context.words.settingsDeleteProfile),
            subtitle: Text(context.words.settingsDeleteProfileNote),
            onTap: busy ? null : remove,
          ),
      ],
    );
  }
}
