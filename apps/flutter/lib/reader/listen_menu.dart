import 'package:material_ui/material_ui.dart';
import '../ui/adaptive.dart';
import '../ui/glass_menu.dart';
import 'i18n/language.dart';
import 'listen_controller.dart';
import 'listen_options.dart';
import 'voice_choices.dart';

Future<void> listenTools(
  BuildContext anchor,
  ListenController p,
  String title, {
  List<(String, IconData, VoidCallback)> reading = const [],
  VoidCallback? close,
}) async {
  final display = displayOf(anchor), w = anchor.words;
  bool previewing = false, resume = false;
  void finishPreview() {
    if (!previewing || !anchor.mounted) return;
    previewing = false;
    p.speaker.stop();
    if (resume &&
        !p.playing &&
        WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
      p.toggle();
    }
  }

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
      GlassMenuItem<VoidCallback>.submenu(
        w.settingsSectionVoice,
        Icons.record_voice_over_outlined,
        const [],
        body: VoiceChoices(p, title),
        onEnter: () {
          previewing = true;
          resume = p.playing;
          p.pause();
        },
        onExit: finishPreview,
      ),
      if (display.couch) speedSubmenu(anchor, p),
      sleepSubmenu(anchor, p),
      if (close != null && !display.short) null,
      if (close != null) GlassMenuItem(close, w.clientCloseBook, Icons.close),
    ],
  );
  finishPreview();
  if (anchor.mounted) selected?.call();
}
