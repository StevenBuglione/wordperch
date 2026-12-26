import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import 'couch_cards.dart';
import 'picture.dart';
import 'words.dart';

class NextCard extends StatelessWidget {
  const NextCard(
    this.watching,
    this.next, {
    required this.child,
    this.small = false,
    super.key,
  });
  final Watching watching;
  final VideoCard next;
  final Widget child;
  final bool small;

  @override
  Widget build(BuildContext context) {
    final words = context.words, left = watching.nextIn;
    final says = watching.asks
        ? words.watchStillThere
        : left == null
        ? words.watchNext
        : '${words.watchNext} · ${words.watchNextIn(left)}';
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        ClipRRect(
          borderRadius: BorderRadius.circular(small ? 14 : 22),
          child: AspectRatio(
            aspectRatio: 16 / 9,
            child: Stack(
              fit: StackFit.expand,
              children: [
                const ColoredBox(color: Color(0xff1c1c20)),
                FilmPicture.wide(
                  watching.films,
                  next,
                  width: WideCard.home.width,
                ),
                if (left != null)
                  Align(
                    alignment: Alignment.bottomCenter,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(16, 0, 16, 14),
                      child: TweenAnimationBuilder<double>(
                        tween: Tween(end: 1 - (left - 1) / Watching.countdown),
                        duration: const Duration(seconds: 1),
                        builder: (_, share, _) => FilmBar(share, height: 5),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
        gap(18),
        Semantics(
          liveRegion: left == null || left == Watching.countdown,
          child: text(
            says,
            small ? 15 : 25,
            weight: FontWeight.w600,
            color: Colors.white.withValues(alpha: .8),
            lines: 2,
          ),
        ),
        gap(4),
        text(
          [?next.within?.short(words), next.title].join(' · '),
          small ? 21 : 32,
          weight: FontWeight.w700,
          tracking: -.6,
          color: Colors.white,
          lines: 2,
        ),
        gap(20),
        child,
      ],
    );
  }
}
