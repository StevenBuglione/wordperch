import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'orb.dart';
import 'talk.dart';

const endRed = Color(0xffe5352b);
const _travel = Cubic(.46, .06, .1, 1);
const _grow = Cubic(.40, .14, .12, 1);

typedef _Control = ({
  String label,
  IconData icon,
  VoidCallback run,
  bool on,
  bool end,
});

class LiveControls extends StatefulWidget {
  const LiveControls(
    this.talk, {
    required this.tint,
    required this.orb,
    required this.seat,
    required this.lift,
    required this.status,
    required this.problem,
    required this.voice,
    required this.choose,
    required this.write,
    required this.foldable,
    required this.introduce,
    required this.met,
    super.key,
  });
  final LiveTalk talk;
  final CoverTint tint;
  final Rect orb, seat;
  final double lift;
  final String status, voice;
  final String? problem;
  final VoidCallback? choose;
  final VoidCallback write, met;
  final bool foldable, introduce;

  @override
  State<LiveControls> createState() => LiveControlsState();
}

class LiveControlsState extends State<LiveControls>
    with SingleTickerProviderStateMixin {
  static const gutter = 8.0, inset = 20.0, face = 60.0;
  late final unfold = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 620),
    reverseDuration: const Duration(milliseconds: 420),
  );
  Timer? folding;
  bool open = false, held = false;

  LiveTalk get talk => widget.talk;
  bool get trouble => widget.problem != null;

  @override
  void initState() {
    super.initState();
    _introduce();
  }

  void _introduce() {
    if (!widget.introduce || widget.lift < 1 || !widget.foldable) return;
    folding = Timer(const Duration(milliseconds: 450), () {
      if (!mounted || open || !widget.foldable) return;
      widget.met();
      show();
    });
  }

  @override
  void didUpdateWidget(LiveControls oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.lift >= 1 && oldWidget.lift < 1) _introduce();
    if (!widget.foldable) {
      if (open) hide();
    } else if (trouble && oldWidget.problem == null) {
      show();
    } else if (!trouble && oldWidget.problem != null) {
      _wait();
    }
  }

  @override
  void dispose() {
    folding?.cancel();
    unfold.dispose();
    super.dispose();
  }

  void show() {
    if (!widget.foldable) return;
    setState(() => open = true);
    if (MediaQuery.disableAnimationsOf(context)) {
      unfold.duration = const Duration(milliseconds: 180);
      unfold.reverseDuration = const Duration(milliseconds: 180);
    }
    unfold.forward().ignore();
    _wait();
  }

  void hide() {
    folding?.cancel();
    setState(() => open = false);
    unfold.reverse().ignore();
  }

  void _wait() {
    folding?.cancel();
    if (!open || held || trouble) return;
    if (MediaQuery.accessibleNavigationOf(context)) return;
    folding = Timer(const Duration(seconds: 4), () {
      if (mounted && !held && !trouble) hide();
    });
  }

  void _toggle() {
    Haptics.press();
    open ? hide() : show();
  }

  List<_Control> _controls(ReaderStrings words) => [
    if (trouble)
      (
        label: words.composerTryAgain,
        icon: Icons.refresh,
        run: () {
          hide();
          talk.tryAgain();
        },
        on: false,
        end: false,
      )
    else
      (
        label: talk.muted ? words.composerUnmute : words.composerMute,
        icon: talk.muted ? Icons.mic_off_outlined : Icons.mic_none_rounded,
        run: () {
          Haptics.press();
          talk.toggleMute();
        },
        on: talk.muted,
        end: false,
      ),
    if (talk.canType)
      (
        label: words.composerType,
        icon: Icons.keyboard_outlined,
        run: () {
          hide();
          widget.write();
        },
        on: false,
        end: false,
      ),
    if (!trouble)
      (
        label: words.composerCaptions,
        icon: Icons.closed_caption_outlined,
        run: () {
          Haptics.select();
          talk.showCaptions(on: !talk.captions);
        },
        on: talk.captions,
        end: false,
      ),
    (
      label: words.composerEnd,
      icon: Icons.close_rounded,
      run: () {
        Haptics.commit();
        unawaited(talk.end());
      },
      on: false,
      end: true,
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final still = MediaQuery.disableAnimationsOf(context);
    return LayoutBuilder(
      builder: (context, box) => TweenAnimationBuilder<Rect?>(
        tween: RectTween(end: widget.orb),
        duration: still ? Duration.zero : const Duration(milliseconds: 900),
        curve: _travel,
        builder: (context, orb, _) => AnimatedBuilder(
          animation: unfold,
          builder: (context, _) => _whole(
            context,
            box.biggest,
            still || widget.lift >= 1
                ? orb!
                : MaterialRectCenterArcTween(
                    begin: widget.seat,
                    end: orb,
                  ).lerp(widget.lift.clamp(0, 1)),
            still: still,
          ),
        ),
      ),
    );
  }

  Widget _whole(
    BuildContext context,
    Size size,
    Rect orb, {
    required bool still,
  }) {
    final words = context.words;
    final t = open
        ? _grow.transform(unfold.value)
        : const Cubic(.5, 0, .2, 1).transform(unfold.value);
    final beside = widget.orb.center.dx > size.width / 2 + 1;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (open)
          Positioned.fill(
            child: Semantics(
              button: true,
              label: words.liveFoldControls,
              onTap: hide,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                excludeFromSemantics: true,
                onTap: hide,
              ),
            ),
          ),
        if (unfold.value > 0)
          _panel(context, size, orb, t, beside: beside, still: still),
        Positioned.fromRect(
          rect: orb.inflate(math.max(0, (cornerReach - orb.width) / 2)),
          child: Semantics(
            button: true,
            expanded: open,
            label: [
              widget.status,
              if (talk.muted && widget.status != words.composerMicOff)
                words.composerMicOff,
              words.liveControls,
            ].join('. '),
            excludeSemantics: true,
            onTap: _toggle,
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: _toggle,
              child: Center(
                child: Opacity(
                  opacity: still
                      ? widget.lift.clamp(0, 1)
                      : const Interval(
                          0,
                          .1,
                        ).transform(widget.lift.clamp(0, 1)),
                  child: LiveOrb(
                    talk.motion,
                    tint: widget.tint,
                    size: orb.width,
                  ),
                ),
              ),
            ),
          ),
        ),
        Positioned(
          left: 0,
          top: 0,
          child: Semantics(
            liveRegion: true,
            label: widget.problem ?? widget.status,
            child: const SizedBox.square(dimension: 1),
          ),
        ),
      ],
    );
  }

  Widget _panel(
    BuildContext context,
    Size size,
    Rect orb,
    double t, {
    required bool beside,
    required bool still,
  }) {
    final scaler = MediaQuery.textScalerOf(context);
    final controls = _controls(context.words);
    final wide = math.min(size.width - gutter * 2, 400.0);
    final across = scaler.scale(1) > 1.3 ? 2 : controls.length;
    final rows = (controls.length / across).ceil();
    final column = (wide - inset * 2 + 12) / across;
    final label = type(14, tracking: -.05, height: 1.2);
    var tallest = 0.0;
    for (final control in controls) {
      tallest = math.max(
        tallest,
        _tall(control.label, label, column - 6, scaler),
      );
    }
    final row = face + 8 + tallest;
    final taken = 52.0 + (beside ? widget.orb.width + 6 : 0);
    final room = wide - inset * 2 - taken;
    final tone = Tones.of(context);
    final headline = type(
      trouble ? 17 : 19,
      weight: FontWeight.w600,
      tracking: -.4,
      height: 1.2,
      color: tone.ink,
    );
    final said = widget.problem ?? widget.status;
    final state = _tall(said, headline, room, scaler) + (trouble ? 0 : 44);
    final foot = math.max(beside ? widget.orb.height : 52.0, state);
    final arrow = beside ? widget.orb.height / 2 : foot / 2;
    final tall = 22 + rows * row + (rows - 1) * 18 + 16 + foot + 14;
    final right = size.width - (size.width - wide) / 2;
    final bottom = beside
        ? widget.orb.bottom + 14
        : size.height - math.max(MediaQuery.viewPaddingOf(context).bottom, 14);
    final whole = Rect.fromLTRB(right - wide, bottom - tall, right, bottom);
    final at = still ? whole : Rect.lerp(orb, whole, t)!;
    final radius = still ? 42.0 : lerpDouble(orb.width / 2, 42, t)!;
    final from = orb.center - whole.topLeft;

    Widget emerge(Offset center, Widget child) {
      if (still) return child;
      final far = ((center - from).distance / (whole.longestSide * 1.1)).clamp(
        0.0,
        1.0,
      );
      final own = Interval(.04 + far * .16, 1).transform(t);
      return Transform.translate(
        offset: (from - center) * (1 - own),
        child: Transform.scale(
          scale: .2 + .8 * own,
          child: Opacity(opacity: ((own - .22) / .5).clamp(0, 1), child: child),
        ),
      );
    }

    final content = SizedBox.fromSize(
      size: whole.size,
      child: Stack(
        children: [
          for (final (i, control) in controls.indexed)
            () {
              final left = inset - 6 + (i % across) * column;
              final top = 22 + (i ~/ across) * (row + 18);
              return Positioned(
                left: left,
                top: top,
                width: column,
                child: emerge(
                  Offset(left + column / 2, top + face / 2),
                  _Button(control, label.copyWith(color: tone.ink)),
                ),
              );
            }(),
          Positioned(
            left: inset + 2,
            bottom: 14,
            height: foot,
            width: room,
            child: emerge(
              Offset(inset + room / 2, whole.height - 14 - foot / 2),
              _state(context, said, headline),
            ),
          ),
          Positioned(
            right: inset - 6 + (beside ? widget.orb.width + 6 : 0),
            bottom: 14 + arrow - 23,
            child: emerge(
              Offset(
                whole.width - inset - 24 - (beside ? widget.orb.width : 0),
                whole.height - 14 - arrow,
              ),
              circle(
                context.words.composerKeepReading,
                Icons.expand_more,
                talk.minimise,
                flat: true,
                size: 46,
              ),
            ),
          ),
        ],
      ),
    );
    return Positioned.fromRect(
      rect: at,
      child: Opacity(
        opacity:
            (still ? unfold.value : (unfold.value * 9).clamp(0, 1)) *
            const Interval(.6, 1).transform(widget.lift.clamp(0, 1)),
        child: Listener(
          onPointerDown: (_) {
            held = true;
            folding?.cancel();
          },
          onPointerUp: (_) {
            held = false;
            _wait();
          },
          onPointerCancel: (_) {
            held = false;
            _wait();
          },
          child: IgnorePointer(
            ignoring: !open,
            child: ExcludeSemantics(
              excluding: !open,
              child: GlassSurface(
                radius: radius,
                overArtwork: true,
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(radius),
                  child: OverflowBox(
                    alignment: Alignment.topLeft,
                    minWidth: whole.width,
                    maxWidth: whole.width,
                    minHeight: whole.height,
                    maxHeight: whole.height,
                    child: Transform.translate(
                      offset: whole.topLeft - at.topLeft,
                      child: content,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _state(BuildContext context, String said, TextStyle style) {
    final tone = Tones.of(context);
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(said, style: style),
        if (!trouble)
          Press(
            '${context.words.composerYourVoice}, ${widget.voice}',
            () => widget.choose?.call(),
            SizedBox(
              height: 44,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Flexible(
                    child: text(
                      widget.voice,
                      16,
                      lines: 1,
                      color: tone.coverCaption,
                      tracking: -.2,
                    ),
                  ),
                  if (widget.choose != null) ...[
                    gap(3),
                    WpGlyph(
                      Icons.chevron_right,
                      size: 16,
                      color: tone.coverCaption,
                    ),
                  ],
                ],
              ),
            ),
            grow: false,
            radius: 12,
          ),
      ],
    );
  }

  static double _tall(
    String words,
    TextStyle style,
    double wide,
    TextScaler scaler,
  ) {
    final painter = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout(maxWidth: math.max(1, wide));
    final tall = painter.height;
    painter.dispose();
    return tall;
  }
}

class _Button extends StatelessWidget {
  const _Button(this.control, this.style);
  final _Control control;
  final TextStyle style;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final paper = tone == Tones.paper;
    final (fill, ink) = control.end
        ? (endRed, Colors.white)
        : control.on
        ? (tone.ink, paper ? Colors.white : const Color(0xff101012))
        : (tone.ink.withValues(alpha: paper ? .08 : .14), tone.ink);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Semantics(
          toggled: control.end ? null : control.on,
          child: Press(
            control.label,
            control.run,
            AnimatedContainer(
              duration: motion(context, 200),
              width: LiveControlsState.face,
              height: LiveControlsState.face,
              alignment: Alignment.center,
              decoration: BoxDecoration(shape: BoxShape.circle, color: fill),
              child: WpGlyph(control.icon, size: 26, color: ink),
            ),
            grow: false,
          ),
        ),
        gap(8),
        ExcludeSemantics(
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: control.run,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 3),
              child: Text(
                control.label,
                textAlign: TextAlign.center,
                style: style,
              ),
            ),
          ),
        ),
      ],
    );
  }
}
