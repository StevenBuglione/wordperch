import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/offline/downloads.dart';
import '../data/offline/kept_item.dart';
import '../ui/row_ring.dart';
import 'book_keep.dart';
import 'book_overview.dart';
import 'i18n/language.dart';
import 'settings/phone_rows.dart';

String sizeLabel(int bytes) {
  if (bytes == 0) return '0 KB';
  if (bytes < 1000000) return '${(bytes ~/ 1000).clamp(1, 1000)} KB';
  final parts = bytes ~/ 100000;
  return parts % 10 == 0 ? '${parts ~/ 10} MB' : '${parts / 10} MB';
}

String entryLabel(KeptItem e) =>
    [?e.book.author, sizeLabel(e.bytes)].join(', ');
const unsentPlace =
    "Your place here hasn't reached your server yet. It stays until it's sent.";

String keepNotice(BuildContext context, KeepNotice notice) {
  final w = context.words;
  return switch (notice) {
    KeepNotice.removed => w.clientRemovedHere,
    KeepNotice.unsent => w.libraryUnsentPlace,
    KeepNotice.scan => w.appSaveScanUnsupported,
    KeepNotice.failed => w.appSaveFailed,
    KeepNotice.full => w.appSaveNoRoom,
  };
}

double keptPixels(BuildContext context) =>
    MediaQuery.sizeOf(context).width * MediaQuery.devicePixelRatioOf(context);

enum KeepLook { phone, row, card }

class KeepSwitch extends StatelessWidget {
  const KeepSwitch(
    this.title,
    this.said,
    this.kept,
    this.change, {
    required this.look,
    super.key,
  });
  final String title, said;
  final bool kept;
  final ValueChanged<bool>? change;
  final KeepLook look;

  @override
  Widget build(BuildContext context) {
    if (look == KeepLook.phone) {
      return RowRing(
        beyond: 12,
        (focused) => SwitchListTile.adaptive(
          onFocusChange: focused,
          contentPadding: EdgeInsets.zero,
          title: Text(title),
          subtitle: Text(said),
          value: kept,
          onChanged: change,
        ),
      );
    }
    final row = PhoneToggle(title, kept, change, subtitle: said);
    return look == KeepLook.card
        ? DecoratedBox(decoration: factsPane(context), child: row)
        : row;
  }
}

class KeepBook extends StatefulWidget {
  const KeepBook(
    this.downloads,
    this.book, {
    this.keep,
    this.look = KeepLook.phone,
    super.key,
  });
  final Downloads downloads;
  final CatalogBook book;
  final BookKeep? keep;
  final KeepLook look;
  @override
  State<KeepBook> createState() => _KeepBook();
}

class _KeepBook extends State<KeepBook> {
  BookKeep? _own;
  late final BookKeep keep =
      widget.keep ?? (_own = BookKeep(widget.downloads, widget.book));

  @override
  void dispose() {
    _own?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: keep,
    builder: (context, _) {
      if (!keep.offered) return const SizedBox.shrink();
      final w = context.words;
      final label = switch ((keep.progress, keep.notice, keep.saved)) {
        (final done?, _, _) => w.clientSavingPercent((100 * done).floor()),
        (_, final notice?, _) => keepNotice(context, notice),
        (_, _, final saved?) => w.libraryBookOfflineSize(
          sizeLabel(saved.bytes),
        ),
        _ => w.clientReadWithoutServer,
      };
      final kept = keep.saved != null || keep.progress != null;
      final change = keep.progress == null
          ? (bool on) => keep.change(on, keptPixels(context))
          : null;
      return KeepSwitch(
        w.settingsFeatureKeep,
        label,
        kept,
        change,
        look: widget.look,
      );
    },
  );
}
