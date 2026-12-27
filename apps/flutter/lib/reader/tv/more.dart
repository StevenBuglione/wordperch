import 'package:material_ui/material_ui.dart';

import '../corners/icons.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../plugins/views.dart';
import 'panel.dart';
import 'voice.dart';

typedef TvMoreActs = ({
  VoidCallback find,
  VoidCallback? talk,
  VoidCallback? note,
  VoidCallback? speak,
  VoidCallback? about,
  VoidCallback? printed,
  VoidCallback? notebook,
  VoidCallback? music,
  ListenController? voice,
});

Future<bool> showTvMore(
  BuildContext context,
  LibrarySession session,
  String title,
  PluginViews views,
  TvMoreActs acts,
) async {
  final chosen = await showTvPanel<VoidCallback>(
    context,
    (_) => _TvMore(session, title, views, acts),
  );
  chosen?.call();
  return chosen != null;
}

class _TvMore extends StatefulWidget {
  const _TvMore(this.session, this.title, this.views, this.acts);
  final LibrarySession session;
  final String title;
  final PluginViews views;
  final TvMoreActs acts;

  @override
  State<_TvMore> createState() => _TvMoreState();
}

class _TvMoreState extends State<_TvMore> {
  late final Future<List<PluginView>> _own = _views();

  Future<List<PluginView>> _views() async {
    if (widget.session.offline) return const [];
    try {
      return await widget.views.load();
    } on Object {
      return const [];
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, acts = widget.acts;
    Widget line(
      String name,
      IconData icon,
      VoidCallback run, {
      bool first = false,
    }) => TvLine(
      name,
      icon: icon,
      first: first,
      run: () => Navigator.pop(context, run),
    );
    return TvPanel(
      w.readerMore,
      ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
        children: [
          line(w.clientFindInBook, CornerIcons.find, acts.find, first: true),
          if (acts.talk case final run?)
            line(w.readerTalk, CornerIcons.talk, run),
          if (acts.voice case final player?)
            ListenableBuilder(
              listenable: player,
              builder: (context, _) => Column(
                children: [
                  tvVoiceLine(context, player, widget.title),
                  tvSleepLine(w, player),
                ],
              ),
            ),
          if (acts.music case final run?)
            line(w.musicTitle, CornerIcons.music, run),
          if (acts.speak case final run?)
            line(w.tvReaderSpeakNote, Icons.mic_none, run),
          if (acts.note case final run?)
            line(w.tvReaderNote, Icons.edit_outlined, run),
          if (acts.notebook case final run?)
            line(w.readerNotebook, CornerIcons.notebook, run),
          if (acts.printed case final run?)
            line(w.clientOriginalPages, Icons.picture_as_pdf_outlined, run),
          if (acts.about case final run?)
            line(w.tvReaderAboutBook, Icons.info_outline, run),
          FutureBuilder(
            future: _own,
            builder: (context, found) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final view in found.data ?? const <PluginView>[])
                  TvLine(
                    view.title,
                    icon: Icons.extension_outlined,
                    run: () => showReaderPlugin(context, widget.views, view),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
