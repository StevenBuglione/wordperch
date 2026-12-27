import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/offline/downloads.dart';
import '../data/offline/kept_item.dart';
import '../ui/row_ring.dart';
import 'account_controls.dart';
import 'book_keep.dart';
import 'book_overview.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'note_history.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/pane.dart';
import 'settings/phone_rows.dart';

String sizeLabel(int bytes) {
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

class SavedSettings extends StatefulWidget {
  const SavedSettings(this.downloads, {super.key});
  final Downloads downloads;
  @override
  State<SavedSettings> createState() => _SavedSettings();
}

class _SavedSettings extends State<SavedSettings> {
  late Future<List<KeptItem>> saved = _list();
  bool dropped = false;

  Future<List<KeptItem>> _list() async {
    final entries = await widget.downloads.items();
    dropped = await widget.downloads.books.takeDropped() || dropped;
    return entries;
  }

  void refresh() {
    if (mounted) setState(() => saved = _list());
  }

  String? note(List<KeptItem> entries) => dropped
      ? context.words.settingsDownloadsDropped
      : entries.isEmpty
      ? context.words.settingsDownloadsNoneNote
      : null;

  Future<void> remove([KeptItem? entry]) async {
    if (!await confirmNote(
          context,
          entry == null
              ? context.words.clientRemoveDownloadsFromThisDevice
              : 'Remove ${entry.book.title} from this device?',
          entry == null
              ? context.words.settingsRemoveDownloadsBody
              : context.words.settingsRemoveBookBody,
          context.words.commonRemove,
        ) ||
        !mounted) {
      return;
    }
    try {
      final stayed = await widget.downloads.remove(entry);
      if (stayed > 0 && mounted) toast(context, unsentPlace);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    refresh();
  }

  Future<void> send() async {
    await widget.downloads.sendPlaces();
    refresh();
  }

  List<Widget> phoneGroups(List<KeptItem> entries, int waiting, int total) {
    final w = context.words;
    return [
      PhoneGroup([
        PhoneRow(w.settingsDownloads, value: sizeLabel(total)),
        if (waiting > 0) ...[
          PhoneRow(
            w.settingsWaitingToSend,
            value: waiting == 1 ? w.client1Place : '$waiting places',
          ),
          SettingsItem(
            w.settingsSendNow,
            action: SettingAction.perform,
            onTap: send,
          ),
        ],
      ], footer: note(entries)),
      if (entries.any((e) => e.automatic))
        PhoneGroup([
          for (final entry in entries.where((e) => e.automatic))
            PhoneRow(entry.book.title, value: sizeLabel(entry.bytes)),
        ], title: w.settingsReadingNow),
      for (final entry in entries.where((e) => !e.automatic))
        PhoneGroup([
          PhoneRow(entry.book.title, subtitle: entryLabel(entry)),
          SettingsItem(
            w.commonRemove,
            action: SettingAction.destructive,
            onTap: () => remove(entry),
          ),
        ]),
      if (entries.isNotEmpty)
        PhoneGroup([
          SettingsItem(
            w.settingsRemoveDownloads,
            action: SettingAction.destructive,
            onTap: remove,
          ),
        ]),
    ];
  }

  @override
  Widget build(BuildContext context) => Subpage.flowing(
    context.words.settingsSavedBooks,
    (context) => Pending(saved, (entries) {
      final waiting = entries.where((e) => e.waiting).length;
      final total = entries.fold(0, (int n, e) => n + e.bytes);
      if (displayOf(context).mobile) {
        return ListView(
          padding: accountInsets(context) + HeadingRoom.inset(context),
          children: phoneGroups(entries, waiting, total),
        );
      }
      return Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: settingsColumn(context, 680)),
          child: ListView(
            padding: flowInsets(context, const EdgeInsets.all(18)),
            children: [
              ListTile(
                title: Text(context.words.settingsDownloads),
                subtitle: Text(
                  [
                    if (entries.isNotEmpty) '${sizeLabel(total)} used.',
                    ?note(entries),
                  ].join(' '),
                ),
              ),
              if (entries.isNotEmpty)
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton(
                    onPressed: remove,
                    child: Text(context.words.settingsRemoveDownloads),
                  ),
                ),
              if (waiting > 0)
                ListTile(
                  title: Text(context.words.settingsWaitingToSend),
                  subtitle: Text(
                    waiting == 1
                        ? context.words.client1Place
                        : '$waiting places',
                  ),
                  trailing: TextButton(
                    onPressed: send,
                    child: Text(context.words.settingsSendNow),
                  ),
                ),
              for (final entry in entries.where((e) => !e.automatic))
                ListTile(
                  title: Text(entry.book.title),
                  subtitle: Text(entryLabel(entry)),
                  trailing: TextButton(
                    onPressed: () => remove(entry),
                    child: Text(context.words.commonRemove),
                  ),
                ),
              for (final entry in entries.where((e) => e.automatic))
                ListTile(
                  title: Text(entry.book.title),
                  subtitle: Text(context.words.settingsReadingNow),
                  trailing: Text(sizeLabel(entry.bytes)),
                ),
            ],
          ),
        ),
      );
    }, retry: refresh),
  );
}
