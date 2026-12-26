import 'dart:async';

import 'package:flutter/services.dart';

import '../../domain/screen_rest.dart';
import '../awake.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../tv_controls.dart';
import '../tv_places.dart';

abstract interface class DockedOnTv {
  void dispose();
}

class TvDock implements DockedOnTv {
  TvDock(this.session, this.player, ReaderStrings Function() words, this.awake)
    : controls = TvControls(player.r, words: words, voice: player) {
    session.showOnTv(controls);
    places = TvPlaces(player.r, () => true, _keepOurs);
    HardwareKeyboard.instance.addHandler(_key);
    player.addListener(_sounds);
    _sounds();
  }
  final LibrarySession session;
  final ListenController player;
  final TvControls controls;
  final ScreenAwake? awake;
  late final TvPlaces places;

  static const _settling = Duration(seconds: 1);
  bool _plays = false;
  Timer? _rest;

  void _sounds() {
    final plays = player.canPause;
    awake?.need(this, plays ? ScreenNeed.throughout : null);
    if (plays == _plays) return;
    _plays = plays;
    _rest?.cancel();
    _rest = plays ? null : Timer(_settling, () => unawaited(_rested()));
  }

  Future<void> _rested() async {
    try {
      if (await player.r.save()) await session.lookAgain();
    } on Object catch (_) {
      return;
    }
  }

  Future<void> _keepOurs() async {
    player.r.journal.acceptRevision();
    player.r.changed = true;
    await player.r.save();
  }

  bool _key(KeyEvent event) {
    final run = switch (event.logicalKey) {
      LogicalKeyboardKey.mediaPlayPause => controls.playPause,
      LogicalKeyboardKey.mediaPlay => controls.play,
      LogicalKeyboardKey.mediaPause ||
      LogicalKeyboardKey.mediaStop => controls.pause,
      LogicalKeyboardKey.mediaRewind ||
      LogicalKeyboardKey.mediaTrackPrevious => controls.back,
      LogicalKeyboardKey.mediaFastForward ||
      LogicalKeyboardKey.mediaTrackNext => controls.forward,
      _ => null,
    };
    if (run == null) return false;
    if (event is KeyDownEvent) run();
    return true;
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(_key);
    player.removeListener(_sounds);
    _rest?.cancel();
    awake?.need(this, null);
    places.dispose();
    session.leaveTv(controls);
    controls.dispose();
  }
}
