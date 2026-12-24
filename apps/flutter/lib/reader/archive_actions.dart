import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/device_picker.dart'
    if (dart.library.js_interop) '../data/web_picker.dart'
    as picker;
import '../data/offline/platform_store.dart';
import '../data/offline/storage.dart';
import '../data/reader_exports.dart';
import '../domain/import_report.dart';
import 'account_controls.dart';
import 'adding/profile_words.dart';
import 'components.dart';
import 'export_page.dart';
import 'i18n/language.dart';
import 'intelligence/departure.dart';
import 'library_session.dart';
import 'session_host.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/phone_rows.dart';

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
        !mounted) {
      return;
    }
    final body = await deleteProfileWords(context, widget.session);
    if (!mounted ||
        !await confirmChange(
          context,
          context.words.settingsDeleteProfileTitle,
          body,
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
    final w = context.words;
    final phone = displayOf(context).mobile;
    Widget entry(SettingsItem row, String footer) =>
        phone ? PhoneGroup([row], footer: footer) : row;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.includeFiles)
          entry(
            SettingsItem(
              w.settingsExportData,
              icon: Icons.file_download_outlined,
              detail: phone ? null : w.settingsExportDataNote,
              onTap: busy
                  ? null
                  : () => openPreference<void>(
                      context,
                      ExportPage(widget.session.api),
                      location: const ReaderLocation(['export'], 'Export'),
                    ),
            ),
            w.settingsExportDataNote,
          ),
        if (widget.includeFiles &&
            widget.session.reader.permissions['upload'] != false)
          entry(
            SettingsItem(
              w.settingsImportExport,
              icon: Icons.upload_file_outlined,
              action: SettingAction.perform,
              detail: phone ? null : w.settingsImportNote,
              onTap: busy ? null : restore,
            ),
            w.settingsImportNote,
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
          entry(
            SettingsItem(
              w.settingsDeleteProfile,
              icon: Icons.person_remove_outlined,
              action: SettingAction.destructive,
              detail: phone ? null : w.settingsDeleteProfileNote,
              onTap: busy ? null : remove,
            ),
            w.settingsDeleteProfileNote,
          ),
      ],
    );
  }
}
