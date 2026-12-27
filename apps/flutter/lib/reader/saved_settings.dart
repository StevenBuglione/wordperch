import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../data/offline/downloads.dart';
import '../data/offline/kept_item.dart';
import '../data/offline/kept_recordings.dart';
import '../data/offline/sound_keeper.dart';
import '../ui/glass_menu.dart';
import '../ui/hold_menu.dart';
import '../ui/swipe_row.dart';
import 'account_controls.dart';
import 'components.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'note_history.dart';
import 'recording_keep.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/pane.dart';
import 'settings/phone_rows.dart';

class SavedSettings extends StatefulWidget {
  const SavedSettings(this.downloads, {super.key});
  final Downloads downloads;
  @override
  State<SavedSettings> createState() => _SavedSettings();
}

class _SavedSettings extends State<SavedSettings> {
  late Future<List<KeptItem>> saved = _list();
  bool dropped = false;
  final swiped = ValueNotifier<Object?>(null);
  SoundKeeper? get keeper => widget.downloads.keeper;
  Set<String> started = const {}, moving = const {};

  @override
  void initState() {
    super.initState();
    keeper?.addListener(moved);
  }

  @override
  void dispose() {
    keeper?.removeListener(moved);
    swiped.dispose();
    super.dispose();
  }

  void moved() {
    if (!mounted) return;
    final now = {
      for (final id in started)
        if (keeper?.progress(id) != null) id,
    };
    final same = now.length == moving.length && now.containsAll(moving);
    moving = now;
    same ? setState(() {}) : refresh();
  }

  int bytesOf(KeptItem entry) => switch (entry) {
    StartedRecording(:final one) => switch (keeper?.progress(one.id)) {
      final share? => (share * one.bytes).round(),
      _ => entry.bytes,
    },
    _ => entry.bytes,
  };

  Future<List<KeptItem>> _list() async {
    final entries = await widget.downloads.stored();
    dropped = await widget.downloads.books.takeDropped() || dropped;
    started = {for (final one in entries.whereType<StartedRecording>()) one.id};
    return entries;
  }

  void refresh() {
    if (!mounted) return;
    setState(() {
      saved = _list();
    });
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
              : context.words.settingsRemoveBookTitle(entry.book.title),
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
      if (stayed > 0 && mounted) {
        toast(context, context.words.libraryPlaceUnsent);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    refresh();
  }

  Future<void> send() async {
    await widget.downloads.sendPlaces();
    refresh();
  }

  Widget saving(StartedRecording entry, {required bool phone}) =>
      StartedDownload(
        widget.downloads,
        entry,
        bytesOf(entry),
        phone: phone,
        swiped: swiped,
        remove: () => remove(entry),
      );

  List<Widget> phoneGroups(List<KeptItem> entries, int waiting, int total) {
    final w = context.words;
    return [
      PhoneGroup([
        PhoneRow(w.settingsDownloads, value: sizeLabel(total)),
        if (waiting > 0) ...[
          PhoneRow(
            w.settingsWaitingToSend,
            value: w.settingsPlacesWaiting(waiting, waiting),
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
        if (entry is StartedRecording)
          PhoneGroup([
            saving(entry, phone: true),
            if (displayOf(context).roomy)
              SettingsItem(
                w.commonRemove,
                action: SettingAction.destructive,
                onTap: () => remove(entry),
              ),
          ])
        else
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
      final total = entries.fold(0, (int n, e) => n + bytesOf(e));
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
                    if (entries.isNotEmpty)
                      context.words.settingsSpaceUsed(sizeLabel(total)),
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
                    context.words.settingsPlacesWaiting(waiting, waiting),
                  ),
                  trailing: TextButton(
                    onPressed: send,
                    child: Text(context.words.settingsSendNow),
                  ),
                ),
              for (final entry in entries.where((e) => !e.automatic))
                if (entry is StartedRecording)
                  saving(entry, phone: false)
                else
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

class StartedDownload extends StatelessWidget {
  const StartedDownload(
    this.downloads,
    this.entry,
    this.bytes, {
    required this.phone,
    required this.swiped,
    required this.remove,
    super.key,
  });
  final Downloads downloads;
  final StartedRecording entry;
  final int bytes;
  final bool phone;
  final ValueNotifier<Object?> swiped;
  final VoidCallback remove;

  SoundKeeper get keeper => downloads.keeper!;
  bool get paused => entry.one.paused && keeper.progress(entry.id) == null;

  Future<void> change(BuildContext context) async {
    try {
      if (paused) return await resumeSaving(context, downloads, entry.id);
      if (keeper.waitsFor(entry.id) == SoundWait.wifi) {
        return await allowMobile(context, keeper, entry.id);
      }
      await keeper.pause(entry.id);
    } on Object catch (error) {
      if (context.mounted) toast(context, humanError(error));
    }
  }

  String action(ReaderStrings words) => paused
      ? words.libraryKeepResume
      : keeper.waitsFor(entry.id) == SoundWait.wifi
      ? words.libraryKeepMobile
      : words.readerPlaybackPause;

  Future<void> menu(BuildContext row) async {
    final words = row.words;
    final chosen = await showGlassMenu<VoidCallback>(
      row,
      dismiss: words.commonClose,
      items: [
        GlassMenuItem(
          () => unawaited(change(row)),
          action(words),
          paused ? Icons.download_outlined : Icons.pause,
        ),
        GlassMenuItem(
          remove,
          words.commonRemove,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (row.mounted) chosen?.call();
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final share = keeper.progress(entry.id) ?? entry.share;
    final said = paused
        ? words.settingsDownloadPaused((100 * share).floor())
        : savingSaid(words, share, keeper.waitsFor(entry.id));
    if (!phone) {
      return ListTile(
        title: Text(entry.book.title),
        subtitle: Text([said, sizeLabel(bytes)].join(', ')),
        onTap: () => unawaited(change(context)),
        trailing: TextButton(
          onPressed: remove,
          child: Text(words.commonRemove),
        ),
      );
    }
    return Semantics(
      customSemanticsActions: {
        CustomSemanticsAction(label: action(words)): () =>
            unawaited(change(context)),
        CustomSemanticsAction(label: words.commonRemove): remove,
      },
      child: SwipeRow(
        opened: swiped,
        actions: [
          (
            label: words.commonRemove,
            icon: Icons.delete_outline,
            color: const Color(0xffff3b30),
            run: remove,
          ),
        ],
        child: Builder(
          builder: (row) => HoldMenu(
            open: () => unawaited(menu(row)),
            child: PhoneRow(
              entry.book.title,
              value: sizeLabel(bytes),
              subtitle: said,
              disclosure: false,
              onTap: () => unawaited(change(row)),
            ),
          ),
        ),
      ),
    );
  }
}
