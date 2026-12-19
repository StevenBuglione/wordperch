import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/reader_exports.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'components.dart';
import 'i18n/language.dart';

class ExportPage extends StatefulWidget {
  const ExportPage(this.api, {this.book, this.title, super.key});
  final Api api;
  final String? book, title;
  @override
  State<ExportPage> createState() => _ExportPage();
}

class _ExportPage extends State<ExportPage> {
  final folder = TextEditingController(text: 'WordPerch');
  String format = 'zip';
  late bool scoped = widget.book != null;
  bool notes = true, reading = true, ask = true, busy = false;
  bool get allowed => !busy && (format != 'zip' || notes || reading || ask);
  @override
  void dispose() {
    folder.dispose();
    super.dispose();
  }

  Future<void> download() async {
    if (!allowed) return;
    setState(() => busy = true);
    try {
      final name = folder.text.trim();
      final link = await ReaderExports(widget.api).archive({
        'format': format,
        'notes': notes,
        'reading': reading,
        'ask': ask,
        'folder': name.isEmpty ? 'WordPerch' : name,
        if (scoped) 'book': widget.book,
      });
      if (!mounted) return;
      await openDownload(link);
      if (mounted) toast(context, context.words.notesExportStarted);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Widget choice(
    String label,
    String detail,
    bool selected,
    VoidCallback toggle,
  ) => ListTile(
    title: Text(label),
    subtitle: Text(detail),
    leading: WpGlyph(
      selected ? Icons.radio_button_checked : Icons.radio_button_unchecked,
    ),
    selected: selected,
    onTap: () => setState(toggle),
  );

  @override
  Widget build(BuildContext context) {
    final book = widget.title ?? 'This book';
    return Subpage(
      context.words.settingsExport,
      Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: Column(
            children: [
              Expanded(
                child: ListView(
                  padding: const EdgeInsets.all(18),
                  children: [
                    Text(
                      'Everything comes from ${widget.api.server.host}. WordPerch keeps no copy anywhere else.',
                    ),
                    gap(18),
                    AccountGroup(context.words.libraryShelfRuleFormat, [
                      choice(
                        'Everything, in one ZIP',
                        'Notes as Markdown, reading as CSV, Ask as JSON, and wordperch.json to put it back.',
                        format == 'zip',
                        () => format = 'zip',
                      ),
                      choice(
                        'Markdown files',
                        'A file per note, with its WordPerch id and version, for Obsidian or any editor.',
                        format == 'markdown',
                        () => format = 'markdown',
                      ),
                      choice(
                        'WordPerch archive',
                        'wordperch.json alone, to import on another WordPerch server.',
                        format == 'json',
                        () => format = 'json',
                      ),
                    ]),
                    if (format == 'markdown') ...[
                      TextField(
                        controller: folder,
                        decoration: InputDecoration(
                          labelText: context.words.notesExportFolderName,
                        ),
                      ),
                      gap(12),
                      Text(context.words.clientUnzipItIntoYourVaultEachBook),
                      gap(20),
                    ],
                    if (format == 'zip')
                      AccountGroup(context.words.notesExportContents, [
                        CheckboxListTile(
                          value: notes,
                          onChanged: (v) => setState(() => notes = v!),
                          title: Text(context.words.settingsNotesHighlights),
                          subtitle: Text(context.words.notesExportNotesAbout),
                        ),
                        CheckboxListTile(
                          value: reading,
                          onChanged: (v) => setState(() => reading = v!),
                          title: Text(context.words.settingsSectionReading),
                          subtitle: Text(context.words.notesExportReadingAbout),
                        ),
                        CheckboxListTile(
                          value: ask,
                          onChanged: (v) => setState(() => ask = v!),
                          title: Text(context.words.settingsAskHistory),
                          subtitle: Text(context.words.notesExportAskAbout),
                        ),
                      ]),
                    if (widget.book != null)
                      AccountGroup(context.words.settingsBooksTitle, [
                        choice(
                          widget.title == null
                              ? 'Only this book'
                              : 'Only $book',
                          'Just this book’s notes and reading.',
                          scoped,
                          () => scoped = true,
                        ),
                        choice(
                          'Every book',
                          'Everything you’ve read and kept.',
                          !scoped,
                          () => scoped = false,
                        ),
                      ]),
                  ],
                ),
              ),
              if (busy) const LinearProgressIndicator(),
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 18,
                  vertical: 8,
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        '${format.toUpperCase()}  ·  ${scoped ? book : 'Every book'}',
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    FilledButton.icon(
                      onPressed: allowed ? download : null,
                      icon: const WpGlyph(Icons.download_outlined),
                      label: Text(context.words.notesExportDownload),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
