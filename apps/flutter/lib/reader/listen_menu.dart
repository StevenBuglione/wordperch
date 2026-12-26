import 'package:material_ui/material_ui.dart';
import '../ui/adaptive.dart';
import '../ui/glass_menu.dart';
import 'i18n/language.dart';
import 'listen_controller.dart';
import 'listen_options.dart';
import 'listening/heard_book.dart';
import 'voice_choices.dart';

class _Preview {
  _Preview(this.anchor, this.player);
  final BuildContext anchor;
  final ListenController player;

  static _Preview? of(BuildContext anchor, HeardBook book) =>
      book is ListenController ? _Preview(anchor, book) : null;

  bool on = false, resume = false;

  void start() {
    on = true;
    resume = player.playing;
    player.pause();
  }

  void finish() {
    if (!on || !anchor.mounted) return;
    on = false;
    player.silence();
    if (resume &&
        !player.playing &&
        WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
      player.toggle();
    }
  }

  GlassMenuItem<VoidCallback> row(String title) => GlassMenuItem.submenu(
    anchor.words.settingsSectionVoice,
    Icons.record_voice_over_outlined,
    const [],
    body: VoiceChoices(player, title),
    onEnter: start,
    onExit: finish,
  );
}

typedef ListenRows = ({
  List<GlassMenuItem<VoidCallback>> rows,
  VoidCallback finish,
});

ListenRows listenRows(BuildContext anchor, HeardBook p, String title) {
  final preview = _Preview.of(anchor, p);
  return (
    rows: [?preview?.row(title), sleepSubmenu(anchor, p)],
    finish: () => preview?.finish(),
  );
}

Future<void> listenTools(
  BuildContext anchor,
  HeardBook p,
  String title, {
  List<(String, IconData, VoidCallback)> reading = const [],
  VoidCallback? close,
}) async {
  final display = displayOf(anchor), w = anchor.words;
  final preview = _Preview.of(anchor, p);
  final selected = await showGlassMenu<VoidCallback>(
    anchor,
    origin: AlignmentDirectional.bottomEnd,
    width: display.couch
        ? 550
        : display.short
        ? 286
        : display.sidePanels
        ? 300
        : 252,
    dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
    items: [
      for (final (label, icon, run) in reading) GlassMenuItem(run, label, icon),
      if (reading.isNotEmpty && !display.short) null,
      ?preview?.row(title),
      if (display.couch) speedSubmenu(anchor, p),
      sleepSubmenu(anchor, p),
      if (close != null && !display.short) null,
      if (close != null) GlassMenuItem(close, w.clientCloseBook, Icons.close),
    ],
  );
  preview?.finish();
  if (anchor.mounted) selected?.call();
}
