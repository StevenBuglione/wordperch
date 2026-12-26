import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/highlights.dart';
import '../../data/reader_exports.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';

String highlightCount(
  ReaderStrings words,
  int count, {
  bool matching = false,
}) => switch ((matching, count)) {
  (true, 1) => words.thinkingOneMatch,
  (true, _) => words.thinkingMatches(count),
  (false, 1) => words.couchMarkedOne,
  (false, _) => words.couchMarkedMany(count),
};

class ExportHighlights extends StatefulWidget {
  const ExportHighlights(this.repo, this.filter, this.count, {super.key});
  final Highlights repo;
  final HighlightFilter filter;
  final int count;
  @override
  State<ExportHighlights> createState() => _ExportHighlights();
}

class _ExportHighlights extends State<ExportHighlights> {
  bool busy = false;
  String format = 'markdown';
  Future<void> export() async {
    if (busy || widget.repo.api.isDisplay || widget.count < 1) return;
    setState(() => busy = true);
    try {
      final reader = ReaderExports(widget.repo.api);
      bool shared = false;
      if (!kIsWeb) {
        final value = await widget.repo.text(widget.filter, format);
        if (!mounted) return;
        try {
          shared =
              await const MethodChannel(
                'wordperch/installation',
              ).invokeMethod<bool>('shareText', value) ??
              false;
        } on MissingPluginException {
          shared = false;
        } on PlatformException {
          shared = false;
        }
      }
      if (!shared && mounted) {
        final target = await reader.highlights({
          'format': format,
          'filter': widget.filter.body,
        });
        if (!mounted) return;
        await openDownload(target);
      }
      if (mounted) Navigator.pop(context);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      text(
        context.words.notesHighlightsExportLabel,
        23,
        bold: true,
        phone: PhoneText.heading,
      ),
      gap(12),
      Text(
        highlightCount(
          context.words,
          widget.count,
          matching: widget.filter.query.isNotEmpty,
        ),
      ),
      for (final md in [true, false])
        ListTile(
          title: Text(
            md ? context.words.clientMarkdown : context.words.clientCSV,
          ),
          subtitle: Text(
            md
                ? context.words.clientForANotesAppSuchAsObsidian
                : context.words.clientForASpreadsheetEachRowIncludesThe,
          ),
          trailing: (format == 'markdown') == md
              ? const WpGlyph(Icons.check)
              : null,
          onTap: busy
              ? null
              : () => setState(() => format = md ? 'markdown' : 'csv'),
        ),
      if (busy) const LinearProgressIndicator(),
      FilledButton.icon(
        onPressed: busy ? null : export,
        icon: const WpGlyph(
          kIsWeb ? Icons.download_outlined : Icons.share_outlined,
        ),
        label: Text(
          kIsWeb
              ? context.words.notesExportDownload
              : context.words.readerShare,
        ),
      ),
    ],
  );
}
