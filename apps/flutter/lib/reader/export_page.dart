import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/reader_exports.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/form_sheet.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';
import 'settings/route.dart';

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
  ) => displayOf(context).mobile
      ? PhoneRow(
          label,
          selected: selected,
          disclosure: false,
          trailing: PhoneCheck(selected),
          onTap: busy ? null : () => setState(toggle),
        )
      : ListTile(
          title: Text(label),
          subtitle: Text(detail),
          leading: WpGlyph(
            selected
                ? Icons.radio_button_checked
                : Icons.radio_button_unchecked,
          ),
          selected: selected,
          onTap: () => setState(toggle),
        );

  @override
  Widget build(BuildContext context) {
    final book = widget.title ?? 'This book';
    final display = displayOf(context);
    final phone = display.mobile;
    final w = context.words;
    final tone = Tones.of(context);
    final source =
        'Everything comes from ${widget.api.server.host}. WordPerch keeps no copy anywhere else.';
    const formats = {
      'zip': (
        'Everything, in one ZIP',
        'Notes as Markdown, reading as CSV, Ask as JSON, and wordperch.json to put it back.',
      ),
      'markdown': (
        'Markdown files',
        'A file per note, with its WordPerch id and version, for Obsidian or any editor.',
      ),
      'json': (
        'WordPerch archive',
        'wordperch.json alone, to import on another WordPerch server.',
      ),
    };
    final options = [
      for (final entry in formats.entries)
        choice(
          entry.value.$1,
          entry.value.$2,
          format == entry.key,
          () => format = entry.key,
        ),
    ];
    final scope = [
      choice(
        widget.title == null ? 'Only this book' : 'Only $book',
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
    ];
    final name = TextField(
      controller: folder,
      enabled: !busy,
      style: phone ? type(21, color: tone.ink) : null,
      decoration: phone
          ? preferenceInput(context, 'WordPerch')
          : InputDecoration(labelText: w.notesExportFolderName),
    );
    final summary =
        '${format.toUpperCase()}  ·  ${scoped ? book : 'Every book'}';
    final action = FilledButton.icon(
      onPressed: allowed ? download : null,
      style: phone
          ? FilledButton.styleFrom(
              minimumSize: const Size(0, 52),
              padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 10),
              backgroundColor: formAccent(tone),
              foregroundColor: formInk(tone),
              textStyle: type(19, bold: true, tracking: -.26),
            )
          : null,
      icon: const WpGlyph(Icons.download_outlined),
      label: Text(w.notesExportDownload),
    );
    final large = MediaQuery.textScalerOf(context).scale(20) > 26;
    final split =
        phone && display.short && display.w - 2 * display.side >= 700 && !large;
    final compact = phone && (display.short || large);
    final moveHelp = !split && (display.w < 380 || display.h < 840 || large);
    const zipHelp =
        'Includes a backup and your choice of Markdown, CSV and JSON files.';
    final selector = phone
        ? PhoneGroup(
            options,
            title: w.libraryShelfRuleFormat,
            footer: format != 'zip'
                ? formats[format]!.$2
                : moveHelp
                ? null
                : zipHelp,
          )
        : AccountGroup(w.libraryShelfRuleFormat, options);
    final sections = [
      (
        w.settingsNotesHighlights,
        w.notesExportNotesAbout,
        notes,
        (bool v) => setState(() => notes = v),
      ),
      (
        w.settingsSectionReading,
        w.notesExportReadingAbout,
        reading,
        (bool v) => setState(() => reading = v),
      ),
      (
        w.settingsAskHistory,
        w.notesExportAskAbout,
        ask,
        (bool v) => setState(() => ask = v),
      ),
    ];
    final details = <Widget>[
      if (format == 'markdown')
        if (phone)
          PhoneGroup(
            [
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 20,
                  vertical: 4,
                ),
                child: Semantics(label: w.notesExportFolderName, child: name),
              ),
            ],
            title: w.notesExportFolderName,
            footer: w.clientUnzipItIntoYourVaultEachBook,
          )
        else ...[
          name,
          gap(12),
          Text(w.clientUnzipItIntoYourVaultEachBook),
          gap(20),
        ],

      if (format == 'zip')
        if (phone)
          PhoneGroup(
            [
              for (final (title, hint, value, change) in sections)
                PhoneToggle(
                  title,
                  value,
                  busy ? null : change,
                  subtitle: split ? null : hint,
                ),
            ],
            title: w.notesExportContents,
            footer: split
                ? sections.map((item) => item.$2).join('  ')
                : moveHelp
                ? zipHelp
                : null,
          )
        else
          AccountGroup(w.notesExportContents, [
            for (final (title, hint, value, change) in sections)
              CheckboxListTile(
                value: value,
                onChanged: (v) => change(v!),
                title: Text(title),
                subtitle: Text(hint),
              ),
          ]),
      if (widget.book != null) AccountGroup(w.settingsBooksTitle, scope),
      if (phone)
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 0, 18, 18),
          child: text(source, 17.5, tracking: -.18, color: muted),
        ),
    ];
    final surface = preferenceBackground(context);
    final soften =
        split &&
        tone != Tones.contrast &&
        !AccessScope.opaque(context) &&
        MediaQuery.viewInsetsOf(context).bottom == 0;
    final scroll = ListView(
      padding: phone
          ? EdgeInsets.fromLTRB(16, 6, 16, soften ? 40 : 4)
          : const EdgeInsets.all(18),
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      children: [
        if (!phone) ...[Text(source), gap(18)],
        if (split)
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(child: selector),
              const SizedBox(width: 20),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: details,
                ),
              ),
            ],
          )
        else ...[
          selector,
          ...details,
        ],
      ],
    );
    return PreferencePage(
      w.settingsExport,
      Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: Column(
            children: [
              Expanded(
                child: soften
                    ? Stack(
                        fit: StackFit.expand,
                        children: [
                          scroll,
                          Positioned(
                            left: 0,
                            right: 0,
                            bottom: 0,
                            height: 62,
                            child: IgnorePointer(
                              child: DecoratedBox(
                                decoration: BoxDecoration(
                                  gradient: LinearGradient(
                                    begin: Alignment.topCenter,
                                    end: Alignment.bottomCenter,
                                    colors: [
                                      surface.withValues(alpha: 0),
                                      surface.withValues(alpha: .86),
                                    ],
                                    stops: const [.38, 1],
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ],
                      )
                    : scroll,
              ),
              if (busy) const LinearProgressIndicator(),
              if (!phone || MediaQuery.viewInsetsOf(context).bottom == 0)
                SafeArea(
                  top: false,
                  bottom: phone,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 18,
                      vertical: 8,
                    ),
                    child: phone && !compact
                        ? Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              text(
                                summary,
                                16,
                                color: muted,
                                align: TextAlign.center,
                                lines: 2,
                              ),
                              gap(8),
                              action,
                            ],
                          )
                        : Row(
                            children: [
                              Expanded(
                                child: Text(
                                  summary,
                                  maxLines: 2,
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                              if (large && phone)
                                Flexible(child: action)
                              else
                                action,
                            ],
                          ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
