import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../composer/book_tint.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../portrait_dock.dart';
import '../shelf_player.dart';
import 'controls.dart';
import 'orb.dart';
import 'stage.dart';
import 'talk.dart';

class CallStrip extends ShelfPlayer {
  const CallStrip(this.session, this.live, {this.collapse = 0, super.key});
  final LibrarySession session;
  final LiveTalk live;
  final double collapse;

  @override
  Widget atCollapse(double fraction) =>
      CallStrip(session, live, collapse: fraction, key: key);

  @override
  Widget build(BuildContext context) => OrbHome(
    live,
    ListenableBuilder(
      listenable: live,
      builder: (context, _) {
        final book = live.book;
        final status = liveStatus(context.words, live);
        return GlassSurface.dock(
          child: SizedBox(
            height: PortraitDock.height,
            child: Row(
              children: [
                Expanded(
                  child: Press(
                    '$status. ${context.words.composerExpand}',
                    live.expand,
                    Padding(
                      padding: const EdgeInsetsDirectional.only(start: 12),
                      child: Row(
                        spacing: 10,
                        children: [
                          if (book != null) BookCover(session, book, 35),
                          BookTint(
                            session,
                            book?.id,
                            (context, tint) =>
                                LiveOrb(live.motion, tint: tint, size: 34),
                          ),
                          Expanded(
                            child: text(
                              status,
                              17 - collapse,
                              weight: FontWeight.w600,
                              lines: 1,
                              tracking: -.32,
                            ),
                          ),
                        ],
                      ),
                    ),
                    grow: false,
                  ),
                ),
                EndCall(live),
              ],
            ),
          ),
        );
      },
    ),
  );
}

class EndCall extends StatelessWidget {
  const EndCall(this.live, {super.key});
  final LiveTalk live;

  @override
  Widget build(BuildContext context) => Press(
    context.words.composerEndTalk,
    () {
      Haptics.commit();
      unawaited(live.end());
    },
    SizedBox.square(
      dimension: PortraitDock.height,
      child: Center(
        child: Container(
          width: 32,
          height: 32,
          alignment: Alignment.center,
          decoration: const BoxDecoration(
            shape: BoxShape.circle,
            color: endRed,
          ),
          child: const WpGlyph(
            Icons.close_rounded,
            size: 17,
            color: Colors.white,
          ),
        ),
      ),
    ),
    grow: false,
  );
}

class OrbHome extends StatefulWidget {
  const OrbHome(this.live, this.child, {super.key});
  final LiveTalk live;
  final Widget child;

  @override
  State<OrbHome> createState() => _OrbHomeState();
}

class _OrbHomeState extends State<OrbHome> {
  @override
  void initState() {
    super.initState();
    widget.live.strips.add(context);
  }

  @override
  void dispose() {
    widget.live.strips.remove(context);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
