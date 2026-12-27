import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'floating.dart';
import 'glass_look.dart';
import 'glass_surface.dart';
import 'motion.dart';
import 'tones.dart';
import 'typography.dart';

typedef NoticeAction = ({String label, VoidCallback tap});

VoidCallback? _standing;

OverlayState _within(BuildContext context) => switch (context) {
  StatefulElement(state: NavigatorState(:final overlay?)) => overlay,
  _ => Overlay.of(context),
};

VoidCallback showGlassNotice(
  BuildContext context,
  String label, {
  NoticeAction? action,
  Duration? stay,
  ValueNotifier<double>? foot,
  VoidCallback? gone,
}) {
  final overlay = Overlay.maybeOf(context) ?? _within(context);
  final isLong =
      label.length > 66 || MediaQuery.accessibleNavigationOf(context);
  final route = ModalRoute.of(context);
  final stage = overlay.context.findRenderObject();
  final beside = stage is RenderBox && stage.hasSize
      ? Floating.lowest(stage)
      : null;
  final tone = Tones.of(
    beside ?? context,
  ).forPhone(increasedContrast: MediaQuery.highContrastOf(context));
  _standing?.call();
  var taken = false;
  late final OverlayEntry entry;
  late final VoidCallback close;
  close = () {
    if (_standing != close) return;
    _standing = null;
    foot?.value = 0;
    if (overlay.mounted) entry.remove();
    entry.dispose();
    if (!taken) gone?.call();
  };

  entry = OverlayEntry(
    builder: (_) => ToneScope(
      tone,
      child: _Notice(
        label,
        isLong,
        route,
        close,
        action: action == null
            ? null
            : (
                label: action.label,
                tap: () {
                  taken = true;
                  close();
                  action.tap();
                },
              ),
        stay: stay,
        foot: foot,
      ),
    ),
  );
  _standing = close;
  overlay.insert(entry);
  return close;
}

class _Notice extends StatefulWidget {
  const _Notice(
    this.label,
    this.isLong,
    this.route,
    this.close, {
    this.action,
    this.stay,
    this.foot,
  });
  final ValueNotifier<double>? foot;
  final Duration? stay;
  final NoticeAction? action;
  final String label;
  final bool isLong;
  final ModalRoute<Object?>? route;
  final VoidCallback close;
  @override
  State<_Notice> createState() => _NoticeState();
}

class _NoticeState extends State<_Notice> with SingleTickerProviderStateMixin {
  late final fade = AnimationController(vsync: this);
  final _box = GlobalKey();
  Timer? timer;
  double? _foot;
  bool _glides = false;

  @override
  void initState() {
    super.initState();
    final shown = switch ((widget.action, widget.isLong)) {
      (null, false) => 3,
      (null, true) => 7,
      (_, false) => 20,
      (_, true) => 60,
    };
    timer = Timer(widget.stay ?? Duration(seconds: shown), () {
      unawaited(fade.reverse().whenComplete(widget.close));
    });
    widget.route?.secondaryAnimation?.addStatusListener(leave);
    widget.route?.animation?.addStatusListener(leave);
    WidgetsBinding.instance.addPostFrameCallback(_follow);
  }

  void leave(AnimationStatus status) {
    if (widget.route?.isCurrent == false) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) widget.close();
      });
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    fade.duration = motion(context, 180);
    if (fade.isDismissed) fade.forward();
  }

  @override
  void dispose() {
    timer?.cancel();
    widget.route?.secondaryAnimation?.removeStatusListener(leave);
    widget.route?.animation?.removeStatusListener(leave);
    fade.dispose();
    if (_standing == widget.close) _standing = null;
    super.dispose();
  }

  double get _lowest =>
      math.max(
        MediaQuery.viewPaddingOf(context).bottom,
        MediaQuery.viewInsetsOf(context).bottom,
      ) +
      Floating.gap;

  void _follow(Duration _) {
    if (!mounted) return;
    WidgetsBinding.instance.addPostFrameCallback(_follow);
    final stage = Overlay.of(context).context.findRenderObject();
    final own = _box.currentContext?.findRenderObject();
    if (stage is! RenderBox || own is! RenderBox || !own.hasSize) return;
    final lowest = stage.size.height - _lowest;
    final foot =
        stage.size.height -
        Floating.foot(
          stage,
          Floating.over(stage, except: own),
          height: own.size.height,
          lowest: lowest,
        );
    widget.foot?.value = own.size.height + foot;
    final before = _foot;
    if (before != null && (before - foot).abs() < .5) return;
    setState(() {
      _glides = before != null && (before - foot).abs() > 40;
      _foot = foot;
    });
  }

  @override
  Widget build(BuildContext context) => AnimatedPositioned(
    duration: _glides ? motion(context, 220) : Duration.zero,
    curve: curve,
    bottom: _foot ?? _lowest,
    left: 18,
    right: 18,
    child: IgnorePointer(
      ignoring: widget.action == null,
      child: Align(
        key: _box,
        alignment: Alignment.topCenter,
        heightFactor: 1,
        child: AnimatedBuilder(
          animation: fade,
          builder: (_, child) => GlassFade(fade.value, child: child!),
          child: Semantics(
            liveRegion: true,
            child: Material(
              type: MaterialType.transparency,
              child: GlassSurface(
                radius: 26,
                heavy: true,
                child: ColoredBox(
                  color: _evens(context),
                  child: _words(context),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );

  static Color _evens(BuildContext context) => !GlassLook.clear(context)
      ? Colors.transparent
      : Tones.of(context) == Tones.paper
      ? const Color(0x99fbfaf7)
      : const Color(0xb83a3a3d);

  Widget _words(BuildContext context) {
    final action = widget.action;
    return Padding(
      padding: action == null
          ? const EdgeInsets.symmetric(horizontal: 20, vertical: 14)
          : const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      child: Wrap(
        alignment: WrapAlignment.center,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          Padding(
            padding: action == null
                ? EdgeInsets.zero
                : const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: text(
              widget.label,
              16,
              weight: FontWeight.w500,
              align: TextAlign.center,
            ),
          ),
          if (action != null)
            TextButton(
              style: TextButton.styleFrom(
                minimumSize: const Size(44, 44),
                padding: const EdgeInsets.symmetric(horizontal: 12),
                foregroundColor: GlassSurface.selection(context),
              ),
              onPressed: action.tap,
              child: Text(
                action.label,
                textAlign: TextAlign.center,
                style: const TextStyle(
                  fontSize: 16,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
        ],
      ),
    );
  }
}
