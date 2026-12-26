import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/reader_exports.dart';
import '../kit.dart';
import '../ui/row_ring.dart';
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
  Widget build(BuildContext context) {
    final w = context.words, d = displayOf(context);
    final phone = d.mobile && !d.short;
    final mark = busy
        ? const SizedBox.square(
            dimension: 22,
            child: CircularProgressIndicator(),
          )
        : const WpGlyph(Icons.file_download_outlined);
    return Semantics(
      container: true,
      child: RowRing(
        beyond: phone ? 12 : 0,
        (focused) => ListTile(
          onFocusChange: focused,
          contentPadding: phone ? EdgeInsets.zero : null,
          leading: phone ? null : mark,
          trailing: phone ? mark : null,
          title: phone
              ? text(w.libraryBookDownloadOriginal, 16, phone: PhoneText.body)
              : Text(w.libraryBookDownloadOriginal),
          subtitle: phone
              ? text(
                  w.libraryBookOriginalNote,
                  14,
                  color: muted,
                  phone: PhoneText.second,
                )
              : Text(w.libraryBookOriginalNote),
          onTap: busy ? null : download,
        ),
      ),
    );
  }
}
