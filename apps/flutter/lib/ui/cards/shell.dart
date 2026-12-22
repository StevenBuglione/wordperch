import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../typography.dart';

class BookTint {
  const BookTint({
    required this.accent,
    required this.glow,
    required this.deep,
    required this.paper,
  });
  final Color accent, glow, deep, paper;

  static const crimson = BookTint(
    accent: Color(0xffff5a4d),
    glow: Color(0xffff9a7a),
    deep: Color(0xff2a0d10),
    paper: Color(0xfff3e7d8),
  );
  static const sea = BookTint(
    accent: Color(0xff4cc3ff),
    glow: Color(0xff9be8ff),
    deep: Color(0xff071d2b),
    paper: Color(0xffe6f1f5),
  );
  static const meadow = BookTint(
    accent: Color(0xff7ed491),
    glow: Color(0xffd6f2a0),
    deep: Color(0xff0e2216),
    paper: Color(0xfff1f3e2),
  );

  static BookTint named(String? name) => switch (name) {
    'sea' => sea,
    'meadow' => meadow,
    _ => crimson,
  };

  static BookTint of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<TintScope>()?.tint ?? crimson;
}

class TintScope extends InheritedWidget {
  const TintScope(this.tint, {required super.child, super.key});
  final BookTint tint;
  @override
  bool updateShouldNotify(TintScope old) => old.tint != tint;
}

const cardInk = Color(0xffffffff);
const cardQuiet = Color(0xffa9a5a8);
const cardLine = Color(0x1affffff);

class CardShell extends StatelessWidget {
  const CardShell({
    required this.child,
    this.title,
    this.detail,
    this.padding = const EdgeInsets.fromLTRB(18, 16, 18, 18),
    this.trailing,
    super.key,
  });
  final Widget child;
  final String? title, detail;
  final Widget? trailing;
  final EdgeInsets padding;

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    return Entrance(
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(28),
          gradient: LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [
              Color.lerp(const Color(0xff1d1c20), tint.deep, .55)!,
              const Color(0xff141316),
            ],
          ),
          border: Border.all(color: const Color(0x17ffffff), width: .8),
        ),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(28),
          child: Padding(
            padding: padding,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: [
                if (title != null) ...[
                  Padding(
                    padding: EdgeInsets.symmetric(
                      horizontal: padding.left == 0 ? 18 : 0,
                    ),
                    child: CardHeading(
                      title!,
                      detail: detail,
                      trailing: trailing,
                    ),
                  ),
                  const SizedBox(height: 14),
                ],
                child,
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class CardHeading extends StatelessWidget {
  const CardHeading(this.title, {this.detail, this.trailing, super.key});
  final String title;
  final String? detail;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Expanded(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 2,
          children: [
            Text(
              title,
              style: type(
                20,
                weight: FontWeight.w700,
                color: cardInk,
                tracking: -.4,
                height: 1.18,
              ),
            ),
            if (detail != null)
              AnimatedSwitcher(
                duration: motion(context, 260),
                layoutBuilder: (current, previous) => Stack(
                  alignment: Alignment.topLeft,
                  children: [...previous, ?current],
                ),
                child: Text(
                  detail!,
                  key: ValueKey(detail),
                  style: type(14, color: cardQuiet, height: 1.32),
                ),
              ),
          ],
        ),
      ),
      ?trailing,
    ],
  );
}

class Entrance extends StatefulWidget {
  const Entrance({required this.child, this.delay = 0, super.key});
  final Widget child;
  final int delay;
  @override
  State<Entrance> createState() => _EntranceState();
}

class _EntranceState extends State<Entrance>
    with SingleTickerProviderStateMixin {
  late final arrive = AnimationController(
    vsync: this,
    duration: Duration(milliseconds: 620 + widget.delay),
  );
  bool started = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (started) return;
    started = true;
    if (MediaQuery.disableAnimationsOf(context)) {
      arrive.value = 1;
    } else {
      arrive.forward();
    }
  }

  @override
  void dispose() {
    arrive.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final start = widget.delay / (620 + widget.delay);
    final eased = CurvedAnimation(
      parent: arrive,
      curve: Interval(start, 1, curve: const Cubic(.16, 1, .3, 1)),
    );
    return AnimatedBuilder(
      animation: eased,
      child: widget.child,
      builder: (context, child) => Opacity(
        opacity: eased.value.clamp(0, 1),
        child: Transform.translate(
          offset: Offset(0, 26 * (1 - eased.value)),
          child: Transform.scale(
            scale: .965 + .035 * eased.value,
            alignment: Alignment.topCenter,
            child: child,
          ),
        ),
      ),
    );
  }
}

class ComeIntoView extends StatefulWidget {
  const ComeIntoView({required this.child, super.key});
  final Widget child;
  @override
  State<ComeIntoView> createState() => _ComeIntoViewState();
}

class _ComeIntoViewState extends State<ComeIntoView> {
  @override
  void initState() {
    super.initState();
    unawaited(Future<void>.delayed(const Duration(milliseconds: 320), show));
  }

  void show() {
    if (!mounted) return;
    unawaited(
      Scrollable.ensureVisible(
        context,
        duration: motion(context, 820),
        curve: Curves.easeInOutCubic,
        alignment: .3,
      ),
    );
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class Ambient extends StatefulWidget {
  const Ambient({
    required this.builder,
    this.seconds = 12,
    this.child,
    super.key,
  });
  final Widget Function(BuildContext context, double turn, Widget? child)
  builder;
  final int seconds;
  final Widget? child;
  @override
  State<Ambient> createState() => _AmbientState();
}

class _AmbientState extends State<Ambient> with SingleTickerProviderStateMixin {
  late final loop = AnimationController(
    vsync: this,
    duration: Duration(seconds: widget.seconds),
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      loop.stop();
    } else if (!loop.isAnimating) {
      loop.repeat();
    }
  }

  @override
  void dispose() {
    loop.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: loop,
    child: widget.child,
    builder: (context, child) => widget.builder(context, loop.value, child),
  );
}

const _hues = <Color>[
  Color(0xff5e7ce2),
  Color(0xffd66ba0),
  Color(0xffe0a458),
  Color(0xff4fb286),
  Color(0xff9b72cf),
  Color(0xff3aa6b9),
  Color(0xffc96f4a),
  Color(0xff8a9a5b),
];

const _known = [
  'jonathan',
  'mina',
  'arthur',
  'renfield',
  'lucy',
  'seward',
  'quincey',
  'helsing',
];

Color hueFor(String id) {
  final name = id.toLowerCase().split(' ').last;
  final known = _known.indexOf(name);
  return _hues[(known >= 0
          ? known
          : name.codeUnits.fold(7, (a, b) => (a * 31 + b) & 0xffff)) %
      _hues.length];
}

class Medallion extends StatelessWidget {
  const Medallion({
    required this.letter,
    required this.color,
    this.size = 52,
    this.dark = false,
    this.ring = false,
    super.key,
  });
  final String letter;
  final Color color;
  final double size;
  final bool dark, ring;

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    return AnimatedContainer(
      duration: motion(context, 320),
      curve: curve,
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        gradient: RadialGradient(
          center: const Alignment(-.4, -.55),
          radius: 1.15,
          colors: dark
              ? const [Color(0xff6b1a1c), Color(0xff16060a)]
              : [
                  Color.lerp(color, Colors.white, .34)!,
                  color,
                  Color.lerp(color, Colors.black, .5)!,
                ],
        ),
        border: Border.all(
          color: ring ? Colors.white : const Color(0x40ffffff),
          width: ring ? 2 : .8,
        ),
        boxShadow: [
          BoxShadow(
            color: (dark ? tint.accent : color).withValues(
              alpha: ring || dark ? .55 : .26,
            ),
            blurRadius: ring ? 26 : 14,
          ),
        ],
      ),
      child: Text(
        letter,
        textScaler: TextScaler.noScaling,
        style: type(
          size * .44,
          book: true,
          weight: FontWeight.w500,
          color: dark ? const Color(0xffffc9bd) : Colors.white,
          height: 1,
        ),
      ),
    );
  }
}

class Pill extends StatelessWidget {
  const Pill(this.label, {this.color, this.icon, super.key});
  final String label;
  final Color? color;
  final IconData? icon;
  @override
  Widget build(BuildContext context) {
    final tone = color ?? cardQuiet;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
      decoration: BoxDecoration(
        color: tone.withValues(alpha: .15),
        borderRadius: BorderRadius.circular(20),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 5,
        children: [
          if (icon != null) Icon(icon, size: 13, color: tone),
          Text(
            label,
            style: type(
              12.5,
              weight: FontWeight.w600,
              color: Color.lerp(tone, Colors.white, .35)!,
              height: 1.2,
            ),
          ),
        ],
      ),
    );
  }
}

double wave(double turn, [double phase = 0]) =>
    math.sin((turn + phase) * math.pi * 2);
