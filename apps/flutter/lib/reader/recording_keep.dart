import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api/models.g.dart';
import '../data/catalog.dart';
import '../data/offline/downloads.dart';
import '../data/offline/kept_recordings.dart';
import '../data/offline/sound_keeper.dart';
import '../ui/row_ring.dart';
import 'components.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'note_history.dart';

class RecordingKeep extends ChangeNotifier {
  RecordingKeep(this.downloads, this.book) : id = book.recording!.id {
    keeper?.addListener(_changed);
    unawaited(look());
  }

  static RecordingKeep? of(Downloads? downloads, CatalogBook book) =>
      downloads != null && (book.recording?.playable ?? false)
      ? RecordingKeep(downloads, book)
      : null;

  final Downloads downloads;
  final CatalogBook book;
  final String id;
  SoundKeeper? get keeper => downloads.keeper;
  KeptRecording? saved;
  bool known = false, asking = false, _closed = false;

  bool get offered => known && (downloads.allowed || saved != null);
  double? get progress => keeper?.progress(id);
  SoundWait? get waits => keeper?.waitsFor(id);
  SoundTrouble? get trouble => keeper?.troubleOf(id);
  bool get alone => book.recorded;

  void _changed() {
    _tell();
    if (progress == null) unawaited(look());
  }

  Future<void> look() async {
    try {
      saved = await keeper?.kept.whole(id);
    } on Object catch (_) {
      return;
    }
    known = true;
    _tell();
  }

  Future<void> change(BuildContext context) async {
    if (asking) return;
    asking = true;
    _tell();
    try {
      await _change(context);
    } on Object catch (error) {
      if (context.mounted) toast(context, humanError(error));
    }
    asking = false;
    await look();
  }

  Future<void> _change(BuildContext context) async {
    final words = context.words, keeper = this.keeper;
    if (keeper == null) {
      toast(context, words.libraryKeepBrowser);
      return;
    }
    if (progress != null) {
      if (waits == SoundWait.wifi) return _allow(context, keeper);
      final sure = await confirmNote(
        context,
        words.libraryKeepStopTitle,
        words.libraryKeepStopBody,
        words.libraryKeepStop,
        destructive: true,
      );
      if (sure) await keeper.stop(id);
      return;
    }
    if (saved case final saved?) {
      if (await downloads.remove(saved) > 0 && context.mounted) {
        toast(context, words.libraryUnsentPlace);
      }
      return;
    }
    final details = await downloads.recordings.details(id);
    final free = await downloads.network.unmetered();
    if (!context.mounted || !await _agreed(context, details, free: free)) {
      return;
    }
    await keeper.keep(book, details, metered: !free);
  }

  Future<bool> _agreed(
    BuildContext context,
    AudiobookDetails details, {
    required bool free,
  }) async {
    final words = context.words, bytes = KeptRecording.sizeOf(details);
    if (!free) return _mobile(context, bytes);
    if (bytes <= SoundKeeper.large) return true;
    return confirmNote(
      context,
      words.libraryKeepLargeTitle(sizeLabel(bytes)),
      words.libraryKeepLargeBody,
      words.libraryKeepOnDevice,
      destructive: false,
    );
  }

  Future<bool> _mobile(BuildContext context, int bytes) => confirmNote(
    context,
    context.words.libraryKeepMobileTitle,
    context.words.libraryKeepMobileBody(sizeLabel(bytes)),
    context.words.libraryKeepMobile,
    destructive: false,
  );

  Future<void> _allow(BuildContext context, SoundKeeper keeper) async {
    final one = await keeper.kept.of(id);
    if (one == null || !context.mounted) return;
    if (await _mobile(context, one.bytes)) await keeper.allowMetered(id);
  }

  String? said(ReaderStrings words) => switch ((progress, trouble, saved)) {
    (final done?, _, _) => switch (waits) {
      SoundWait.wifi => words.libraryKeepWaitsWifi((100 * done).floor()),
      SoundWait.server => words.libraryKeepWaitsServer((100 * done).floor()),
      null => words.clientSavingPercent((100 * done).floor()),
    },
    (_, SoundTrouble.room, _) => words.appSaveNoRoom,
    (_, SoundTrouble.failed, _) => words.appSaveFailed,
    (_, _, final saved?) => words.libraryBookOfflineSize(
      sizeLabel(saved.bytes),
    ),
    _ => null,
  };

  void _tell() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    keeper?.removeListener(_changed);
    super.dispose();
  }
}

class KeepRecording extends StatefulWidget {
  const KeepRecording(this.downloads, this.book, {this.keep, super.key});
  final Downloads downloads;
  final CatalogBook book;
  final RecordingKeep? keep;
  @override
  State<KeepRecording> createState() => _KeepRecording();
}

class _KeepRecording extends State<KeepRecording> {
  RecordingKeep? _own;
  late final keep =
      widget.keep ?? (_own = RecordingKeep(widget.downloads, widget.book));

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
      final words = context.words;
      return RowRing(
        beyond: 12,
        (focused) => SwitchListTile.adaptive(
          onFocusChange: focused,
          contentPadding: EdgeInsets.zero,
          title: Text(
            keep.alone ? words.settingsFeatureKeep : words.libraryKeepRecording,
          ),
          subtitle: Text(
            keep.keeper == null
                ? words.libraryKeepBrowser
                : keep.said(words) ?? words.libraryKeepListen,
          ),
          value: keep.saved != null || keep.progress != null,
          onChanged: keep.asking || keep.keeper == null
              ? null
              : (_) => unawaited(keep.change(context)),
        ),
      );
    },
  );
}
