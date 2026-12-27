import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart';

import '../data/api/models.g.dart';
import '../data/catalog.dart';
import '../data/offline/downloads.dart';
import '../data/offline/kept_recordings.dart';
import '../data/offline/sound_keeper.dart';
import '../data/plays_here.dart';
import '../ui/dialog_choice.dart';
import 'components.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'listening/recorded_line.dart';
import 'note_history.dart';

enum _Paused { resume, remove }

Future<bool> _mobile(BuildContext context, int bytes) => confirmNote(
  context,
  (w) => w.libraryKeepMobileTitle,
  (w) => w.libraryKeepMobileBody(sizeLabel(bytes)),
  (w) => w.libraryKeepMobile,
  destructive: false,
);

Future<void> allowMobile(
  BuildContext context,
  SoundKeeper keeper,
  String id,
) async {
  final one = await keeper.kept.of(id);
  if (one == null || !context.mounted) return;
  if (await _mobile(context, one.bytes)) await keeper.allowMetered(id);
}

Future<void> resumeSaving(
  BuildContext context,
  Downloads downloads,
  String id,
) async {
  final keeper = downloads.keeper!, one = await keeper.kept.of(id);
  if (one == null) return;
  final ask = !one.metered && !await downloads.network.unmetered();
  if (!context.mounted || ask && !await _mobile(context, one.bytes)) return;
  await keeper.resume(id, metered: ask);
}

String savingSaid(ReaderStrings words, double done, SoundWait? waits) {
  final percent = (100 * done).floor();
  return switch (waits) {
    SoundWait.wifi => words.libraryKeepWaitsWifi(percent),
    SoundWait.server => words.libraryKeepWaitsServer(percent),
    null => words.clientSavingPercent(percent),
  };
}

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
  double? paused;
  bool known = false, asking = false, _closed = false;

  bool get offered =>
      known && (downloads.allowed || saved != null || paused != null);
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
      final one = await keeper?.kept.of(id);
      saved = one != null && one.whole ? one : null;
      paused = one != null && one.paused ? await keeper?.kept.share(one) : null;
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
      if (waits == SoundWait.wifi) return allowMobile(context, keeper, id);
      final sure = await confirmNote(
        context,
        (words) => words.libraryKeepStopTitle,
        (words) => words.libraryKeepStopBody,
        (words) => words.libraryKeepStop,
        destructive: true,
      );
      if (sure) await keeper.stop(id);
      return;
    }
    if (paused case final done?) return _paused(context, keeper, done);
    if (saved case final saved?) {
      if (await downloads.remove(saved) > 0 && context.mounted) {
        toast(context, words.libraryUnsentPlace);
      }
      return;
    }
    final details = await downloads.recordings.details(id);
    if (!await anyPlaysHere(details)) {
      if (context.mounted) {
        toast(context, unheardIn(words, onlyFormatOf(details)));
      }
      return;
    }
    final free = await downloads.network.unmetered();
    if (!context.mounted || !await _agreed(context, details, free: free)) {
      return;
    }
    await keeper.keep(book, details, metered: !free);
  }

  Future<void> _paused(
    BuildContext context,
    SoundKeeper keeper,
    double done,
  ) async {
    void Function() say(BuildContext c, _Paused answer) =>
        () => Navigator.pop(c, answer);
    final answer = await showCupertinoDialog<_Paused>(
      context: context,
      builder: (c) => CupertinoAlertDialog(
        title: Text(c.words.libraryKeepPausedTitle),
        content: Text(c.words.libraryKeepPausedBody((100 * done).floor())),
        actions: [
          DialogChoice(
            isDefaultAction: true,
            onPressed: say(c, _Paused.resume),
            child: Text(c.words.libraryKeepResume),
          ),
          DialogChoice(
            isDestructiveAction: true,
            onPressed: say(c, _Paused.remove),
            child: Text(c.words.clientRemoveDownload),
          ),
          DialogChoice(
            onPressed: () => Navigator.pop(c),
            child: Text(c.words.commonCancel),
          ),
        ],
      ),
    );
    if (answer == _Paused.remove) return keeper.stop(id);
    if (answer != _Paused.resume) return;
    if (context.mounted) await resumeSaving(context, downloads, id);
  }

  Future<bool> _agreed(
    BuildContext context,
    AudiobookDetails details, {
    required bool free,
  }) async {
    final bytes = KeptRecording.sizeOf(details);
    if (!free) return _mobile(context, bytes);
    if (bytes <= SoundKeeper.large) return true;
    return confirmNote(
      context,
      (words) => words.libraryKeepLargeTitle(sizeLabel(bytes)),
      (words) => words.libraryKeepLargeBody,
      (words) => words.libraryKeepOnDevice,
      destructive: false,
    );
  }

  String? said(ReaderStrings words) => switch ((progress, trouble, saved)) {
    (final done?, _, _) => savingSaid(words, done, waits),
    _ when paused != null => words.libraryKeepPaused((100 * paused!).floor()),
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
  const KeepRecording(
    this.downloads,
    this.book, {
    this.keep,
    this.look = KeepLook.phone,
    super.key,
  });
  final Downloads downloads;
  final CatalogBook book;
  final RecordingKeep? keep;
  final KeepLook look;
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
      return KeepSwitch(
        keep.alone ? words.settingsFeatureKeep : words.libraryKeepRecording,
        keep.keeper == null
            ? words.libraryKeepBrowser
            : keep.said(words) ?? words.libraryKeepListen,
        keep.saved != null || keep.progress != null || keep.paused != null,
        keep.asking || keep.keeper == null
            ? null
            : (_) => unawaited(keep.change(context)),
        look: widget.look,
      );
    },
  );
}
