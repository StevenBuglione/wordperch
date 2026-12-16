import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../../data/highlights.dart';
import '../../data/reader_exports.dart';
import '../../kit.dart';
import '../components.dart';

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
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      text('Export highlights', 23, bold: true),
      gap(12),
      Text(
        '${widget.count} ${widget.filter.query.isEmpty ? '' : 'matching '}${widget.count == 1 ? 'highlight' : 'highlights'}',
      ),
      for (final md in [true, false])
        ListTile(
          title: Text(md ? 'Markdown' : 'CSV'),
          subtitle: Text(
            md
                ? 'For a notes app such as Obsidian. Each passage is quoted with your notes and tags.'
                : 'For a spreadsheet. Each row includes the book, chapter, note, tags and dates.',
          ),
          trailing: (format == 'markdown') == md
              ? const Icon(Icons.check)
              : null,
          onTap: busy
              ? null
              : () => setState(() => format = md ? 'markdown' : 'csv'),
        ),
      if (busy) const LinearProgressIndicator(),
      FilledButton.icon(
        onPressed: busy ? null : export,
        icon: Icon(kIsWeb ? Icons.download_outlined : Icons.share_outlined),
        label: Text(kIsWeb ? 'Download' : 'Share'),
      ),
    ],
  );
}
