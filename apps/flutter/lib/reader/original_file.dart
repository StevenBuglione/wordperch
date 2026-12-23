import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/reader_exports.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';

class OriginalFile extends StatefulWidget {
  const OriginalFile(this.api, this.book, {super.key});
  final Api api;
  final CatalogBook book;
  @override
  State<OriginalFile> createState() => _OriginalFile();
}

class _OriginalFile extends State<OriginalFile> {
  bool busy = false;
  Future<void> download() async {
    if (busy) return;
    setState(() => busy = true);
    try {
      final uri = await ReaderExports(widget.api).original(widget.book);
      if (!mounted) return;
      await openDownload(uri);
      if (mounted) toast(context, context.words.libraryBookOriginalDownloading);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    child: ListTile(
      leading: busy
          ? const SizedBox.square(
              dimension: 22,
              child: CircularProgressIndicator(),
            )
          : const WpGlyph(Icons.file_download_outlined),
      title: Text(context.words.libraryBookDownloadOriginal),
      subtitle: Text(context.words.libraryBookOriginalNote),
      onTap: busy ? null : download,
    ),
  );
}
