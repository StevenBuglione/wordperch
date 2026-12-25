import 'package:flutter/services.dart';

import '../../domain/screen_rest.dart';
import '../awake.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../tv_controls.dart';
import '../tv_places.dart';

class TvDock {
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

  void _sounds() =>
      awake?.need(this, player.canPause ? ScreenNeed.throughout : null);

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

  void dispose() {
    HardwareKeyboard.instance.removeHandler(_key);
    player.removeListener(_sounds);
    awake?.need(this, null);
    places.dispose();
    session.leaveTv(controls);
    controls.dispose();
  }
}
