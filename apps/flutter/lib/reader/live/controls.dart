import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/growing_glass.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'fold.dart';
import 'glide.dart';
import 'orb.dart';
import 'panel_plan.dart';
import 'seats.dart';
import 'talk.dart';
import 'unmute.dart';

const endRed = Color(0xffe5352b);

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
    required this.seats,
    required this.seat,
    required this.lift,
    required this.status,
    required this.problem,
    required this.voice,
    required this.choose,
    required this.write,
    required this.foldable,
    required this.ground,
    super.key,
  });
  final LiveTalk talk;
  final CoverTint tint;
  final Rect orb;
  final LiveSeats seats;
  final ValueGetter<Rect> seat;
  final Animation<double> lift;
  final String status, voice;
  final String? problem;
  final VoidCallback? choose;
  final VoidCallback write;
  final bool foldable;
  final GlobalKey ground;

  @override
  State<LiveControls> createState() => LiveControlsState();
}

class LiveControlsState extends State<LiveControls>
    with TickerProviderStateMixin {
  late final unfold = AnimationController(vsync: this);
  late final glide = RectGlide(this, widget.orb);
  late final way = Listenable.merge([unfold, glide, widget.lift]);
  late final _raised = widget.lift.drive(
    CurveTween(curve: const Interval(.6, 1)),
  );
  late final seen = AnimationMin(unfold.drive(PanelFold.seen), _raised);
  late final calm = AnimationMin(unfold, _raised);
  StillBackdrop? backdrop;
  PanelPlan? _plan;
  Object? _drawn;
  List<Widget> _faces = const [];
  Timer? folding;
  bool open = false, held = false, moving = false;
  bool _asked = false, _stayed = false, _covers = false, _still = false;
  bool _dark = false, _rose = false;
  int _aims = 0;

  static final _unfolding = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 440),
  );
  static final _folding = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 360),
  );
  static const _near = Tolerance(distance: .002, velocity: .02);

  LiveTalk get talk => widget.talk;
  bool get trouble => widget.problem != null;
  bool get stays => trouble || talk.muted && !talk.stage.opened;

  double get lifted => widget.lift.value.clamp(0.0, 1.0);

  Rect get orbNow => _still || lifted >= 1
      ? glide.value
      : MaterialRectCenterArcTween(
          begin: widget.seat(),
          end: glide.value,
        ).lerp(lifted);

  @override
  void initState() {
    super.initState();
    _covers = talk.stage.opened;
    widget.lift.addListener(_risen);
    _risen();
  }

  void _risen() {
    final rose = lifted >= 1;
    if (rose == _rose) return;
    _rose = rose;
    if (rose) _introduce();
  }

  void _introduce() {
    if (!widget.foldable || talk.stage.opened) return;
    folding = Timer(const Duration(milliseconds: 450), () {
      if (mounted && !open) show();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _still = MediaQuery.disableAnimationsOf(context);
  }

  @override
  void didUpdateWidget(LiveControls oldWidget) {
    super.didUpdateWidget(oldWidget);
    glide.aim(widget.orb, still: _still || lifted <= 0);
    final covers = talk.stage.opened;
    if (!widget.foldable) {
      if (open) hide();
    } else if (trouble && oldWidget.problem == null) {
      show();
    } else if (covers && !_covers && !_asked && !trouble) {
      if (open) hide();
    } else if (_stayed && !stays || covers != _covers) {
      _wait();
    }
    _stayed = stays;
    _covers = covers;
  }

  @override
  void dispose() {
    folding?.cancel();
    widget.lift.removeListener(_risen);
    unfold.dispose();
    glide.dispose();
    backdrop?.dispose();
    super.dispose();
  }

  void show({bool asked = false}) {
    if (!widget.foldable) return;
    _asked = asked;
    _aim(1);
    _wait();
  }

  void hide() {
    folding?.cancel();
    _aim(0);
  }

  void _aim(double to) {
    final mine = ++_aims;
    setState(() {
      open = to == 1;
      moving = true;
    });
    if (backdrop == null || _dark != (Tones.of(context) == Tones.phoneDark)) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _copyGround());
    }
    final done = _still
        ? unfold.animateTo(to, duration: const Duration(milliseconds: 180))
        : unfold.animateWith(
            SpringSimulation(
              to == 1 ? _unfolding : _folding,
              unfold.value,
              to,
              unfold.velocity,
              tolerance: _near,
              snapToEnd: true,
            ),
          );
    unawaited(
      done.then((_) {
        if (mounted && mine == _aims) _arrive();
      }, onError: (Object _) {}),
    );
  }

  void _copyGround() {
    if (!mounted || !moving || !clearGlass(context)) return;
    final dark = Tones.of(context) == Tones.phoneDark;
    final copied = StillBackdrop.behind(widget.ground, dark: dark);
    if (copied == null) return;
    final old = backdrop;
    setState(() {
      backdrop = copied;
      _dark = dark;
    });
    old?.dispose();
  }

  void _arrive() {
    final old = open ? null : backdrop;
    setState(() {
      moving = false;
      if (!open) backdrop = null;
    });
    old?.dispose();
  }

  void _wait() {
    folding?.cancel();
    if (!open || held || stays) return;
    if (MediaQuery.accessibleNavigationOf(context)) return;
    if (_asked && !talk.stage.opened) return;
    folding = Timer(Duration(seconds: _asked ? 10 : 5), () {
      if (mounted && !held && !stays) hide();
    });
  }

  void _toggle() {
    Haptics.press();
    open ? hide() : show(asked: true);
  }

  void _hold({required bool on}) {
    held = on;
    if (on) _asked = true;
    _wait();
  }

  List<_Control> _controls(ReaderStrings words) => [
    if (trouble)
      (
        label: words.composerTryAgain,
        icon: Icons.refresh,
        run: () {
          Haptics.press();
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
    if (widget.choose != null)
      (
        label: words.composerYourVoice,
        icon: Icons.record_voice_over_outlined,
        run: () {
          Haptics.press();
          hide();
          widget.choose?.call();
        },
        on: false,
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

  PanelFold? get _fold => switch (_plan) {
    final plan? => PanelFold(plan.whole, orbNow, unfold.value, still: _still),
    _ => null,
  };

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (open)
          Positioned.fill(
            key: const ValueKey('around'),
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
        if (widget.foldable || moving)
          Positioned.fill(
            key: const ValueKey('panel'),
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: widget.seats.sideways ? 1.3 : 1.6,
              child: Builder(builder: _panel),
            ),
          ),
        Positioned.fill(
          key: const ValueKey('orb'),
          child: ListenableBuilder(
            listenable: Listenable.merge([glide, widget.lift]),
            builder: (context, _) => Stack(children: [_orb(words, orbNow)]),
          ),
        ),
        UnmuteHint(
          key: const ValueKey('unmute'),
          orb: widget.orb,
          seats: widget.seats,
          shown: talk.muted && widget.foldable && !open && !trouble,
          run: () {
            Haptics.press();
            talk.toggleMute();
          },
        ),
        Positioned(
          key: const ValueKey('said'),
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

  Widget _orb(ReaderStrings words, Rect orb) => Positioned.fromRect(
    rect: orb.inflate(math.max(0, (cornerReach - orb.width) / 2)),
    child: IgnorePointer(
      ignoring: !widget.foldable,
      child: ExcludeSemantics(
        excluding: !widget.foldable,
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
                opacity: _still
                    ? lifted
                    : const Interval(0, .1).transform(lifted),
                child: LiveOrb(talk.motion, tint: widget.tint, size: orb.width),
              ),
            ),
          ),
        ),
      ),
    ),
  );

  Widget _panel(BuildContext context) {
    final controls = _controls(context.words);
    final tone = Tones.of(context);
    final label = type(14, tracking: -.05, height: 1.2, color: tone.ink);
    final headline = type(
      trouble ? 17 : 19,
      weight: FontWeight.w600,
      tracking: -.4,
      height: 1.2,
      color: tone.ink,
    );
    final said = widget.problem ?? widget.status;
    final plan = _plan = PanelPlan.reuse(
      _plan,
      PanelNeeds(
        seats: widget.seats,
        orb: widget.orb,
        labels: [for (final control in controls) control.label],
        said: said,
        label: label,
        headline: headline,
        detail: trouble ? 0 : 22 + MediaQuery.textScalerOf(context).scale(22),
        scaler: MediaQuery.textScalerOf(context),
      ),
    );
    return Visibility(
      visible: open || moving,
      maintainState: true,
      maintainAnimation: true,
      maintainSize: true,
      child: FadeTransition(
        opacity: _still ? calm : seen,
        child: Listener(
          onPointerDown: (_) => _hold(on: true),
          onPointerUp: (_) => _hold(on: false),
          onPointerCancel: (_) => _hold(on: false),
          child: IgnorePointer(
            ignoring: !open,
            child: ExcludeSemantics(
              excluding: !open,
              child: GrowingGlass(
                motion: way,
                shape: () => _fold?.shape ?? RRect.zero,
                backdrop: moving ? backdrop : null,
                child: Flow(
                  delegate: _Contents(way, () => _fold!, plan),
                  children: _kept(context, controls, said, label, headline),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  List<Widget> _kept(
    BuildContext context,
    List<_Control> controls,
    String said,
    TextStyle label,
    TextStyle headline,
  ) {
    final now = (
      controls.map((it) => '${it.label} ${it.on}').join('\n'),
      said,
      widget.voice,
      label,
      headline,
      trouble,
      context.words.composerKeepReading,
    );
    if (now == _drawn) return _faces;
    _drawn = now;
    return _faces = [
      for (final control in controls) _Button(control, label),
      _state(context, said, headline),
      circle(
        context.words.composerKeepReading,
        Icons.expand_more,
        talk.minimise,
        flat: true,
        size: 46,
      ),
    ];
  }

  Widget _state(BuildContext context, String said, TextStyle style) {
    final tone = Tones.of(context);
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(said, style: style),
        if (!trouble) ...[
          gap(2),
          text(widget.voice, 15, lines: 1, color: tone.coverCaption),
        ],
      ],
    );
  }
}

class _Contents extends FlowDelegate {
  _Contents(Listenable way, this.fold, this.plan) : super(repaint: way);
  final ValueGetter<PanelFold> fold;
  final PanelPlan plan;

  @override
  BoxConstraints getConstraintsForChild(int i, BoxConstraints constraints) =>
      plan.constraints(i);

  @override
  void paintChildren(FlowPaintingContext context) {
    final now = fold();
    if (now.t <= 0) return;
    for (var i = 0; i < context.childCount; i++) {
      final (:at, :scale) = now.place(plan.spots[i].topLeft);
      context.paintChild(
        i,
        transform: Matrix4.identity()
          ..translateByDouble(at.dx, at.dy, 0, 1)
          ..scaleByDouble(scale, scale, 1, 1),
      );
    }
  }

  @override
  bool shouldRelayout(_Contents old) => old.plan != plan;

  @override
  bool shouldRepaint(_Contents old) => old.plan != plan;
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
              width: PanelPlan.face,
              height: PanelPlan.face,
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
