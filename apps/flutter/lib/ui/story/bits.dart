import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../glass_surface.dart';
import '../motion.dart';
import '../press.dart';
import '../tokens.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'look.dart';

class StoryPill extends StatelessWidget {
  const StoryPill(
    this.label,
    this.run, {
    this.quiet = false,
    this.glass = false,
    this.icon,
    this.held,
    super.key,
  });
  final String label;
  final VoidCallback? run, held;
  final bool quiet, glass;
  final IconData? icon;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final ink = quiet ? look.ink : look.onButton;
    return AnimatedOpacity(
      duration: motion(context, 180),
      opacity: run == null ? .38 : 1,
      child: IgnorePointer(
        ignoring: run == null,
        child: Press(
          label,
          run ?? () {},
          onLongPress: held,
          feel: true,
          _ground(
            look,
            Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 8,
              children: [
                if (icon case final icon?) WpGlyph(icon, size: 20, color: ink),
                Flexible(
                  child: Text(
                    label,
                    textScaler: MediaQuery.textScalerOf(
                      context,
                    ).clamp(maxScaleFactor: 1.6),
                    textAlign: TextAlign.center,
                    style: type(
                      17,
                      weight: FontWeight.w600,
                      color: ink,
                      tracking: -.3,
                      height: 1.2,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _ground(StoryLook look, Widget label) {
    final inside = Container(
      constraints: const BoxConstraints(minHeight: 52),
      padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 13),
      alignment: Alignment.center,
      child: label,
    );
    if (quiet && glass) return GlassSurface(radius: 30, child: inside);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: quiet ? look.raised : look.button,
        borderRadius: BorderRadius.circular(30),
      ),
      child: inside,
    );
  }
}

class StoryRound extends StatelessWidget {
  const StoryRound(this.icon, this.label, this.run, {super.key});
  final IconData icon;
  final String label;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    feel: true,
    SizedBox.square(
      dimension: 44,
      child: GlassSurface(
        child: Center(
          child: WpGlyph(icon, size: 21, color: StoryLook.of(context).ink),
        ),
      ),
    ),
  );
}

enum FaceMark { none, chosen, right, wrong }

class StoryFace extends StatelessWidget {
  const StoryFace(
    this.person, {
    this.size = 48,
    this.mark = FaceMark.none,
    this.ring,
    super.key,
  });
  final StoryPerson person;
  final double size;
  final FaceMark mark;
  final Color? ring;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final color = look.face(person.tone);
    final edge = switch (mark) {
      FaceMark.right => look.yes,
      FaceMark.wrong => look.no,
      FaceMark.chosen => look.ink,
      FaceMark.none => null,
    };
    return SizedBox.square(
      dimension: size,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          AnimatedContainer(
            duration: motion(context, 220),
            padding: EdgeInsets.all(edge == null ? 0 : size * .055),
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              border: edge == null
                  ? null
                  : Border.all(color: edge, width: size * .035 + .6),
            ),
            child: DecoratedBox(
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                border: ring == null
                    ? null
                    : Border.all(color: ring!, width: 2),
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [
                    Color.lerp(color, Colors.white, .16)!,
                    Color.lerp(color, Colors.black, .14)!,
                  ],
                ),
              ),
              child: Center(
                child: person.kind != StoryKind.place
                    ? MediaQuery.withNoTextScaling(
                        child: Text(
                          person.letters,
                          style: type(
                            size * .37,
                            weight: FontWeight.w600,
                            color: Colors.white,
                            tracking: -size * .008,
                            height: 1,
                          ),
                        ),
                      )
                    : WpGlyph(
                        Icons.place_outlined,
                        size: size * .5,
                        color: Colors.white,
                      ),
              ),
            ),
          ),
          if (mark == FaceMark.right || mark == FaceMark.wrong)
            Positioned(
              right: -2,
              bottom: -2,
              child: StoryTick(
                right: mark == FaceMark.right,
                size: size * .24 + 8,
              ),
            ),
        ],
      ),
    );
  }
}

class StoryTick extends StatelessWidget {
  const StoryTick({required this.right, this.size = 24, super.key});
  final bool right;
  final double size;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return SizedBox.square(
      dimension: size,
      child: DecoratedBox(
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: right ? look.yes : look.no,
        ),
        child: Center(
          child: WpGlyph(
            right ? Icons.check_rounded : Icons.close_rounded,
            size: size * .62,
            color: look.dark ? Colors.black : Colors.white,
          ),
        ),
      ),
    );
  }
}

class StoryPassage extends StatelessWidget {
  const StoryPassage({
    required this.passage,
    required this.lit,
    required this.chapter,
    required this.open,
    this.marked = false,
    this.here = false,
    this.size = 18,
    this.tint,
    super.key,
  });
  final String passage, lit;
  final int chapter;
  final VoidCallback open;
  final bool marked, here;
  final double size;
  final Color? tint;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), words = look.words;
    final at = lit.isEmpty ? -1 : passage.indexOf(lit);
    final style = type(size, book: true, color: look.told, height: 1.46);
    final dim = style.copyWith(color: look.quiet);
    final bright = style.copyWith(
      color: look.ink,
      backgroundColor: tint ?? (marked ? look.marker : null),
    );
    return Press(
      '$passage ${words.chapter(chapter)}',
      open,
      radius: UiCorner.group,
      feel: true,
      Container(
        padding: const EdgeInsets.fromLTRB(20, 17, 20, 14),
        decoration: BoxDecoration(
          color: look.raised,
          borderRadius: BorderRadius.circular(UiCorner.group),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 12,
          children: [
            Text.rich(
              TextSpan(
                style: at < 0 ? style : dim,
                children: at < 0
                    ? [
                        TextSpan(text: passage),
                        if (here) const WidgetSpan(child: _Here()),
                      ]
                    : [
                        TextSpan(text: passage.substring(0, at)),
                        TextSpan(text: lit, style: bright),
                        TextSpan(text: passage.substring(at + lit.length)),
                      ],
              ),
            ),
            Row(
              spacing: 7,
              children: [
                if (marked) ...[
                  WpGlyph(Icons.highlight, size: 17, color: look.quiet),
                  Expanded(child: _small(look, words.marked)),
                ] else
                  const Spacer(),
                _small(look, words.chapter(chapter)),
                WpGlyph(Icons.chevron_right, size: 15, color: look.quiet),
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _small(StoryLook look, String words) => Text(
    words,
    style: type(14, weight: FontWeight.w500, color: look.quiet, tracking: -.1),
  );
}

class _Here extends StatelessWidget {
  const _Here();
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(left: 5),
    child: Container(
      width: 3,
      height: 18,
      decoration: BoxDecoration(
        color: StoryLook.of(context).here,
        borderRadius: BorderRadius.circular(2),
      ),
    ),
  );
}

class Arrive extends StatelessWidget {
  const Arrive({required this.child, this.shown = true, super.key});
  final Widget child;
  final bool shown;

  @override
  Widget build(BuildContext context) => AnimatedSwitcher(
    duration: motion(context, 420),
    switchInCurve: curve,
    switchOutCurve: Curves.easeInCubic,
    layoutBuilder: (now, before) =>
        Stack(alignment: Alignment.topLeft, children: [...before, ?now]),
    child: child,
  );
}

class Grow extends StatelessWidget {
  const Grow(this.time, {required this.child, super.key});
  final int time;
  final Widget child;

  @override
  Widget build(BuildContext context) => MediaQuery.disableAnimationsOf(context)
      ? child
      : AnimatedSize(
          duration: motion(context, time),
          curve: curve,
          alignment: Alignment.topCenter,
          child: child,
        );
}
