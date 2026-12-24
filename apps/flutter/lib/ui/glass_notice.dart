import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'motion.dart';
import 'tones.dart';
import 'typography.dart';

final _active = Expando<OverlayEntry>();

typedef NoticeAction = ({String label, VoidCallback tap});

VoidCallback showGlassNotice(
  BuildContext context,
  String label, {
  NoticeAction? action,
  Duration? stay,
  ValueNotifier<double>? foot,
}) {
  final overlay = Overlay.of(context);
  final tone = Tones.of(
    context,
  ).forPhone(increasedContrast: MediaQuery.highContrastOf(context));
  final isLong =
      label.length > 66 || MediaQuery.accessibleNavigationOf(context);
  final route = ModalRoute.of(context);
  final previous = _active[overlay];
  previous?.remove();
  previous?.dispose();
  late final OverlayEntry entry;
  void close() {
    if (_active[overlay] != entry) return;
    _active[overlay] = null;
    foot?.value = 0;
    if (overlay.mounted) entry.remove();
    entry.dispose();
  }

  entry = OverlayEntry(
    builder: (_) => ToneScope(
      tone,
      child: _Notice(
        label,
        isLong,
        route,
        close,
        action: action,
        stay: stay,
        foot: foot,
      ),
    ),
  );
  _active[overlay] = entry;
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
  Timer? timer;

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
    super.dispose();
  }

  void _measure() {
    final box = context.findRenderObject();
    if (!mounted || box is! RenderBox || !box.hasSize) return;
    widget.foot?.value = box.size.height + _below(context);
  }

  static double _below(BuildContext context) =>
      math.max(
        MediaQuery.viewPaddingOf(context).bottom,
        MediaQuery.viewInsetsOf(context).bottom,
      ) +
      10;

  @override
  Widget build(BuildContext context) {
    final foot = widget.foot != null;
    if (foot) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _measure();
      });
    }
    return Positioned(
      top: foot ? null : MediaQuery.viewPaddingOf(context).top + 64,
      bottom: foot ? _below(context) : null,
      left: 18,
      right: 18,
      child: IgnorePointer(
        ignoring: widget.action == null,
        child: Align(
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
                  child: _words(context),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _words(BuildContext context) {
    final action = widget.action;
    return Padding(
      padding: action == null
          ? const EdgeInsets.symmetric(horizontal: 20, vertical: 14)
          : const EdgeInsetsDirectional.fromSTEB(20, 4, 8, 4),
      child: Wrap(
        alignment: WrapAlignment.center,
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 8,
        children: [
          text(
            widget.label,
            16,
            weight: FontWeight.w500,
            align: TextAlign.center,
          ),
          if (action != null)
            TextButton(
              style: TextButton.styleFrom(
                minimumSize: const Size(44, 44),
                padding: const EdgeInsets.symmetric(horizontal: 12),
                foregroundColor: GlassSurface.selection(context),
              ),
              onPressed: () {
                widget.close();
                action.tap();
              },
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
