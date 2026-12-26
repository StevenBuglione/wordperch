import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/films.dart';
import '../../data/remote.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../remote_screen.dart';
import 'round_key.dart';

List<RemoteNow> filmTvs(LibrarySession session) => [
  for (final tv in session.tvs.on)
    if (tv.can('watch')) tv,
];

Future<bool> playOnTv(
  BuildContext context,
  LibrarySession session,
  RemoteNow tv,
  VideoCard card,
) async {
  final words = context.words;
  try {
    await RemoteControl(session.api).command(tv.id, 'watch:${card.work}');
    if (!context.mounted) return true;
    showRemote(context, session, tv.id, tv.name);
    return true;
  } on ApiFailure catch (failure) {
    if (!context.mounted) return false;
    toast(
      context,
      failure.code == 'display_not_on'
          ? words.libraryMenuTvOff(tv.name)
          : humanError(failure),
    );
    return false;
  }
}

class PlayOnTvKey extends StatelessWidget {
  const PlayOnTvKey(this.session, this.chosen, {super.key});
  final LibrarySession session;
  final ValueChanged<RemoteNow> chosen;

  Future<void> _press(BuildContext anchor, List<RemoteNow> tvs) async {
    Haptics.press();
    if (tvs.length == 1) return chosen(tvs.single);
    final id = await showGlassMenu<String>(
      anchor,
      dismiss: anchor.words.commonClose,
      heading: anchor.words.remoteChooseTv,
      items: [for (final tv in tvs) GlassMenuItem(tv.id, tv.name, Icons.tv)],
    );
    final tv = tvs.where((one) => one.id == id).firstOrNull;
    if (tv != null) chosen(tv);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session.tvs,
    builder: (context, _) {
      final tvs = filmTvs(session), words = context.words;
      if (tvs.isEmpty) return const SizedBox.shrink();
      return Builder(
        builder: (anchor) => RoundKey(
          tvs.length == 1
              ? words.watchPlayOn(tvs.single.name)
              : words.watchPlayOnTv,
          Icons.tv,
          () => unawaited(_press(anchor, tvs)),
        ),
      );
    },
  );
}
