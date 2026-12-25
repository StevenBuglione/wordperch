import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'desk.dart';
import 'pad.dart';
import 'start_here.dart';

class RemoteQuiet extends StatelessWidget {
  const RemoteQuiet(this.session, this.desk, this.name, {super.key});
  final LibrarySession session;
  final RemoteDesk desk;
  final String name;

  @override
  Widget build(BuildContext context) {
    final now = desk.now;
    final w = context.words, tones = Tones.of(context);
    if (now == null && !desk.known && desk.reachable) {
      return const CircularProgressIndicator.adaptive();
    }
    final (title, note) = switch (now) {
      null when desk.reachable => (w.remoteLeft(name), null),
      null => (w.remoteAsleep(name), null),
      final now when now.live => (w.remoteHomeTitle, w.remoteHomeNote),
      _ => (w.remoteOffTitle, w.remoteOffNote),
    };
    final presses = now != null && now.live && desk.presses;
    final words = ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 380),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 32),
        child: Column(
          children: [
            if (!presses) ...[
              WpGlyph(Icons.tv, size: 54, color: tones.secondary),
              gap(18),
            ],
            Text(
              title,
              textAlign: TextAlign.center,
              style: type(22, weight: FontWeight.w700, color: tones.ink),
            ),
            if (note != null && !presses) ...[
              gap(8),
              Text(
                note,
                textAlign: TextAlign.center,
                style: type(17, color: tones.secondary, height: 1.35),
              ),
            ],
          ],
        ),
      ),
    );
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          words,
          if (now != null && now.live) ...[
            gap(presses ? 18 : 24),
            StartOnTv(session, desk, key: ValueKey(desk.id)),
            if (presses) ...[gap(28), RemotePad(desk), gap(20)],
          ],
        ],
      ),
    );
  }
}
