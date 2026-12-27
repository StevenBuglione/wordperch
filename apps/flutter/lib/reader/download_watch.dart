import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/offline/download_sign.dart';
import '../data/offline/sound_keeper.dart';
import 'i18n/language.dart';

class DownloadWatch {
  DownloadWatch(
    this.keeper,
    this.sign,
    this.words, {
    this.patience = const Duration(minutes: 5),
  }) {
    keeper.addListener(_look);
    sign.listen(pause: (id) => unawaited(keeper.pause(id)), ended: _pause);
    _life = AppLifecycleListener(onResume: _return);
    _look();
  }

  static DownloadWatch? of(
    SoundKeeper? keeper,
    ReaderStrings Function() words, {
    DownloadSign? sign,
  }) => switch ((keeper, sign ?? deviceDownloadSign())) {
    (final keeper?, final sign?) => DownloadWatch(keeper, sign, words),
    _ => null,
  };

  final SoundKeeper keeper;
  final DownloadSign sign;
  final ReaderStrings Function() words;
  final Duration patience;
  late final AppLifecycleListener _life;
  DownloadSaid? _said;
  Timer? _away;
  bool _paused = false, _closed = false;

  void _look() {
    if (_closed || _paused) return;
    final one = keeper.fetching;
    if (one == null) {
      _patient();
      return _hide();
    }
    final done = keeper.progress(one.id);
    if (done == null) return;
    final percent = (100 * done).floor(), words = this.words();
    final waits = keeper.waitsFor(one.id) == SoundWait.server;
    if (!waits) {
      _patient();
    } else if (_away == null) {
      _away = Timer(patience, _hide);
    } else if (!_away!.isActive) {
      return;
    }
    final said = (
      id: one.id,
      title: one.book.title,
      text: waits
          ? words.libraryKeepWaitsServer(percent)
          : words.clientSavingPercent(percent),
      percent: percent,
      heading: words.settingsDownloads,
      pause: words.readerPlaybackPause,
    );
    if (said == _said) return;
    _said = said;
    unawaited(_show(said));
  }

  Future<void> _show(DownloadSaid said) async {
    if (!await sign.show(said) && _said != null) _pause();
  }

  void _patient() {
    _away?.cancel();
    _away = null;
  }

  void _hide() {
    if (_said == null) return;
    _said = null;
    unawaited(sign.hide());
  }

  void _pause() {
    _paused = true;
    _patient();
    _hide();
  }

  void _return() {
    _paused = false;
    _patient();
    _look();
  }

  void dispose() {
    _closed = true;
    keeper.removeListener(_look);
    _life.dispose();
    _patient();
    _hide();
    sign.leave();
  }
}
