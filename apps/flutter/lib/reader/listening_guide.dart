import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';

class ListeningGuide extends StatelessWidget {
  static const spreadWidth = 600.0;
  const ListeningGuide(
    this.session,
    this.book,
    this.player,
    this.guide, {
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;
  final Widget guide;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final ink = Tones.of(context);
    final large = MediaQuery.textScalerOf(context).scale(1) > 1.4;
    return BookLight(
      session,
      book,
      dim: .08,
      immersive: true,
      SafeArea(
        left: false,
        right: false,
        bottom: false,
        child: LayoutBuilder(
          builder: (context, box) {
            final height = box.maxHeight;
            final safe = MediaQuery.paddingOf(context);
            final compact = height < 540 && box.maxWidth >= 550;
            final roomy =
                height >= 540 && box.maxWidth >= spreadWidth && !large;
            final room = (height >= 610 || roomy) && !large;
            final smallArt = compact && height >= 336 && !large;
            final transport = Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (room || smallArt) ...[
                  gap(
                    smallArt
                        ? 12
                        : roomy
                        ? height * .075
                        : 22,
                  ),
                  BookCover(
                    session,
                    book,
                    smallArt
                        ? (height * .195).clamp(62, 108)
                        : (height * .26).clamp(130, 258),
                    lifted: true,
                  ),
                  gap(smallArt ? 2 : 16),
                ],
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 22,
                    vertical: 6,
                  ),
                  child: text(
                    book.title,
                    19,
                    bold: true,
                    lines: 1,
                    align: TextAlign.center,
                    phone: PhoneText.body,
                  ),
                ),
                if (height >= 280)
                  ListenableBuilder(
                    listenable: player,
                    builder: (context, _) {
                      return Row(
                        mainAxisAlignment: MainAxisAlignment.center,
                        spacing: 20,
                        children: [
                          circle(
                            words.clientPreviousSentence,
                            Icons.skip_previous_rounded,
                            () => player.skip(-1),
                            flat: true,
                          ),
                          circle(
                            player.canPause
                                ? words.readerPlaybackPause
                                : words.settingsPlay,
                            player.canPause
                                ? Icons.pause_rounded
                                : Icons.play_arrow_rounded,
                            player.toggle,
                            primary: true,
                            size: compact ? 48 : 56,
                          ),
                          circle(
                            words.clientNextSentence,
                            Icons.skip_next_rounded,
                            () => player.skip(1),
                            flat: true,
                          ),
                        ],
                      );
                    },
                  ),
                gap(room ? 26 : 8),
              ],
            );
            return Column(
              children: [
                if (roomy)
                  SizedBox(
                    height: height * .68,
                    child: Align(
                      alignment: Alignment.topCenter,
                      child: transport,
                    ),
                  )
                else
                  transport,
                Expanded(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        stops: const [0, .17, 1],
                        colors: [
                          ink.canvas.withValues(alpha: .35),
                          ink.canvas.withValues(alpha: .92),
                          ink.canvas,
                        ],
                      ),
                    ),
                    child: SingleChildScrollView(
                      padding: EdgeInsets.fromLTRB(
                        safe.left + 20,
                        compact ? 4 : 14,
                        safe.right + 20,
                        safe.bottom + 24,
                      ),
                      child: guide,
                    ),
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}
