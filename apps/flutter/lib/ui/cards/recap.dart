import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'vignette.dart';

class Recap extends StatefulWidget {
  const Recap({
    required this.pages,
    required this.page,
    required this.turn,
    required this.done,
    this.closing = 'Keep reading',
    super.key,
  });
  final List<Fields> pages;
  final int page;
  final ValueChanged<int> turn;
  final VoidCallback done;
  final String closing;
  @override
  State<Recap> createState() => _RecapState();
}

class _RecapState extends State<Recap> with SingleTickerProviderStateMixin {
  late final clock = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 8200),
  )..addStatusListener(_ended);
  bool held = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!clock.isAnimating && clock.value == 0) clock.forward();
  }

  @override
  void didUpdateWidget(Recap old) {
    super.didUpdateWidget(old);
    if (old.page != widget.page) clock.forward(from: 0);
  }

  @override
  void dispose() {
    clock.dispose();
    super.dispose();
  }

  void _ended(AnimationStatus status) {
    if (status == AnimationStatus.completed) step(1, byHand: false);
  }

  void step(int by, {bool byHand = true}) {
    final next = widget.page + by;
    if (next >= widget.pages.length) return;
    if (byHand) Haptics.selection();
    if (next < 0) {
      clock.forward(from: 0);
    } else {
      widget.turn(next);
    }
  }

  void hold(bool on) {
    if (on == held) return;
    setState(() => held = on);
    on ? clock.stop() : clock.forward();
  }

  @override
  Widget build(BuildContext context) {
    if (widget.pages.isEmpty) return const SizedBox.shrink();
    final page = widget.pages[widget.page.clamp(0, widget.pages.length - 1)];
    final safe = MediaQuery.paddingOf(context);
    final last = widget.page >= widget.pages.length - 1;
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTapUp: (d) =>
          step(d.localPosition.dx < context.size!.width * .3 ? -1 : 1),
      onLongPressStart: (_) => hold(true),
      onLongPressEnd: (_) => hold(false),
      child: Stack(
        fit: StackFit.expand,
        children: [
          AnimatedSwitcher(
            duration: motion(context, 900),
            child: AnimatedBuilder(
              key: ValueKey(widget.page),
              animation: clock,
              child: LayoutBuilder(
                builder: (context, box) => Align(
                  alignment: Alignment.topCenter,
                  child: SizedBox(
                    height: box.maxHeight > box.maxWidth
                        ? box.maxHeight * .76
                        : box.maxHeight,
                    child: Vignette(page['scene']),
                  ),
                ),
              ),
              builder: (context, child) => Transform.scale(
                scale:
                    1.02 +
                    (widget.page.isEven ? 1 : -1) * .035 * clock.value +
                    .035,
                alignment: Alignment(widget.page.isEven ? .4 : -.4, -.3),
                child: child,
              ),
            ),
          ),
          const DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  Color(0x99000000),
                  Color(0x00000000),
                  Color(0x00000000),
                  Color(0xff0b0a0c),
                  Color(0xff0b0a0c),
                ],
                stops: [0, .18, .5, .735, 1],
              ),
            ),
          ),
          AnimatedOpacity(
            duration: motion(context, 200),
            opacity: held ? 0 : 1,
            child: Stack(
              children: [
                Positioned(
                  left: 18,
                  right: 18,
                  top: safe.top + 8,
                  child: Row(
                    spacing: 4,
                    children: [
                      for (var i = 0; i < widget.pages.length; i++)
                        Expanded(
                          child: ClipRRect(
                            borderRadius: BorderRadius.circular(3),
                            child: SizedBox(
                              height: 3,
                              child: AnimatedBuilder(
                                animation: clock,
                                builder: (context, _) => ColoredBox(
                                  color: const Color(0x4dffffff),
                                  child: FractionallySizedBox(
                                    alignment: Alignment.centerLeft,
                                    widthFactor: i < widget.page
                                        ? 1
                                        : i == widget.page
                                        ? clock.value
                                        : 0,
                                    child: const ColoredBox(
                                      color: Colors.white,
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
                Positioned(
                  left: 26,
                  right: 26,
                  bottom: safe.bottom + 26,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    key: ValueKey('words ${widget.page}'),
                    children: [
                      Text(
                        page.text('chapters'),
                        style: type(
                          14,
                          weight: FontWeight.w600,
                          color: const Color(0xffe8dcd6),
                        ),
                      ),
                      const SizedBox(height: 6),
                      Reveal(
                        page.text('title'),
                        style: type(
                          39,
                          book: true,
                          weight: FontWeight.w500,
                          color: Colors.white,
                          height: 1.04,
                          tracking: -.9,
                          optical: true,
                        ),
                      ),
                      const SizedBox(height: 12),
                      Reveal(
                        page.text('text'),
                        delay: 450,
                        style: type(
                          18,
                          color: const Color(0xfff0eaec),
                          height: 1.42,
                        ),
                      ),
                      AnimatedSize(
                        duration: motion(context, 420),
                        curve: curve,
                        child: last
                            ? Padding(
                                padding: const EdgeInsets.only(top: 22),
                                child: Entrance(
                                  delay: 900,
                                  child: BigButton(widget.closing, widget.done),
                                ),
                              )
                            : const SizedBox(width: double.infinity),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class Reveal extends StatefulWidget {
  const Reveal(
    this.words, {
    required this.style,
    this.delay = 120,
    this.align,
    super.key,
  });
  final TextAlign? align;
  final String words;
  final TextStyle style;
  final int delay;
  @override
  State<Reveal> createState() => _RevealState();
}

class _RevealState extends State<Reveal> with SingleTickerProviderStateMixin {
  late List<String> words = widget.words.split(' ');
  late final show = AnimationController(vsync: this)..duration = length;

  Duration get length =>
      Duration(milliseconds: widget.delay + 500 + words.length * 48);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      show.value = 1;
    } else if (show.value == 0) {
      show.forward();
    }
  }

  @override
  void didUpdateWidget(Reveal old) {
    super.didUpdateWidget(old);
    if (old.words == widget.words) return;
    words = widget.words.split(' ');
    show
      ..duration = length
      ..forward(from: 0);
  }

  @override
  void dispose() {
    show.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: show,
    builder: (context, _) {
      final now = show.value * length.inMilliseconds - widget.delay;
      return Text.rich(
        textAlign: widget.align,
        TextSpan(
          children: [
            for (final (i, word) in words.indexed)
              TextSpan(
                text: i == words.length - 1 ? word : '$word ',
                style: widget.style.copyWith(
                  color: widget.style.color!.withValues(
                    alpha: Curves.easeOut.transform(
                      ((now - i * 48) / 460).clamp(0, 1),
                    ),
                  ),
                ),
              ),
          ],
        ),
      );
    },
  );
}

class BigButton extends StatefulWidget {
  const BigButton(this.label, this.run, {this.quiet = false, super.key});
  final String label;
  final VoidCallback run;
  final bool quiet;
  @override
  State<BigButton> createState() => _BigButtonState();
}

class _BigButtonState extends State<BigButton> {
  bool down = false;
  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    label: widget.label,
    excludeSemantics: true,
    child: GestureDetector(
      onTapDown: (_) => setState(() => down = true),
      onTapCancel: () => setState(() => down = false),
      onTapUp: (_) => setState(() => down = false),
      onTap: () {
        Haptics.press();
        widget.run();
      },
      child: AnimatedScale(
        scale: down ? .965 : 1,
        duration: motion(context, 140),
        curve: curve,
        child: Container(
          height: 52,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: widget.quiet ? const Color(0x24ffffff) : Colors.white,
            borderRadius: BorderRadius.circular(30),
          ),
          child: Text(
            widget.label,
            style: type(
              17,
              weight: FontWeight.w600,
              color: widget.quiet ? Colors.white : Colors.black,
              tracking: -.2,
            ),
          ),
        ),
      ),
    ),
  );
}
